//! The Starship (SPEC §6.1 Starship Piece and Starship, §6.2 When launched, §6.3 Launch; R1852000–R1852007):
//! Stinkyscape's ship built from the pieces that die, ahead of the set's cards.
//!
//! - **The piece.** Starship Piece is a keyword with no rule until the card dies (§4.5: the state check's
//!   collection or a Sacrifice, never a card a replacement sends elsewhere). Then, once the death pass has
//!   returned its Reborn bodies and reported its graveyard (`state_check`'s last step), a copy of it fuses
//!   into the Dormant Starship of the player whose graveyard it entered, who controlled it as it died (R77,
//!   `subsystems::fuse`), summoning one first if they have none (R1852000, R1852002, R2618000). The copy is
//!   the piece's base version (`piece_copy`, R2521000); a discard or a mill fuses nothing.
//! - **The hull.** The Dormant Starship (`DORMANT_STARSHIP_DEF_ID`) is a 0/0 Unit that prints Dormant
//!   (`slumber.rs`) and the hull (`StaticFlags.starship_hull`); entering the field it starts a memory
//!   (`CardInstance.starship`) of the pieces it holds (R1852005). It is summoned into its owner's backrow,
//!   the middle first, standing there, else their unit row the same way (R2249000), else stacked on top of
//!   their lane-3 unit zone, Locked or not, and the copy fuses into it at once, so no state check reads it at
//!   0/0. A Fuse never makes it a piece (R1852001).
//! - **The launch.** While Dormant its one ability is the engine's launch, Activate: (4) (`launch_decl`,
//!   `STARSHIP_LAUNCH_COST`, moved by "your Starship launch costs (N)", R1852006), which awakens it; any
//!   awakening of a hull is its launch (`slumber::awaken_card` calls `launch`): it takes a random name
//!   (R1852004), `starshipLaunched` goes out, its fused Cries fire as a triggered Cry does
//!   (R467: prompts for its controller), then its fused "When launched" triggers answer the event (R1852003).
//!   It takes no keyword: it holds the Starship tag, which the layers read as Flying and Ranged (R3038000,
//!   R3038001).
//! - **The exile.** A Stack card played onto a Dormant Starship lands and is exiled before it resolves
//!   (R1852007), the one exception to R1839003.
//!
//! Every field is optional and absent on every card that is not a Starship, so a game without one serializes,
//! hashes and replays exactly as before (D14).

use crate::config::{
    DORMANT_STARSHIP_DEF_ID, STARSHIP_FULL_ROW_LANE, STARSHIP_LANE_ORDER, STARSHIP_LAUNCH_COST,
    STARSHIP_LAUNCH_USES, STARSHIP_NAMES,
};
use crate::script::{ActivationCost, ActivationDecl, ActivationUses, EngineSink, TriggerDef, hook};
use crate::state::{
    CardInstance, GameState, ModifierKind, StarshipMemory, StarshipPieceRecord, find_instance,
    find_instance_mut, new_instance,
};
use crate::subsystems::fuse::{FuseArgs, fuse};
use crate::wire::{GameEvent, GameEventType, KeywordKind, PlayerId, Row, Tag, Zone, ZoneName, has_keyword};
use crate::zones::{
    PlaceOnFieldOptions, ZoneSlot, is_open, place_on_field, place_standing_on_field, takes_move,
};

/// R1852003: the id of a Dormant Starship's launch, its one ability while Dormant.
pub const STARSHIP_LAUNCH_ABILITY: &str = "launch";

// Reads

/// R1852000: whether a card the death pass collects, read as it stood before it moved, dies as a piece.
pub fn dies_as_piece(state: &GameState, card: &CardInstance) -> bool {
    is_starship_piece(state, card)
}

/// R1852000, R1859003: whether a card is a Starship Piece now, read through the layers. A face-down
/// card has no text in force (R1487000), so a card set face-down is no piece played (#131).
pub fn is_starship_piece(state: &GameState, card: &CardInstance) -> bool {
    !crate::preview::is_face_down(state, card)
        && has_keyword(
            &crate::layers::unit_view(state, card).keywords,
            KeywordKind::StarshipPiece,
        )
}

/// R1852000: whether a card's running text is a Starship's hull (`StaticFlags.starship_hull`).
pub fn is_hull(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).starship_hull == Some(true)
}

/// R1852000, R1852005: a hull arriving from off the field as a Unit, face-up, starts a Starship's memory,
/// empty. A move from one field zone to another is no arrival (R638), so it keeps the memory it has.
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

/// R1852000: whether the card is a Dormant Starship (on the field, not launched).
pub fn is_dormant_starship(card: &CardInstance) -> bool {
    card.starship.is_some() && crate::slumber::is_slumbering(card)
}

/// R1852003: whether the card is a Starship that has launched (on the field: R78's reset takes the
/// memory off as it leaves).
pub fn is_launched_starship(card: &CardInstance) -> bool {
    card.starship
        .as_ref()
        .is_some_and(|memory| memory.launched.is_some())
}

/// R1852000, R1852005: `player`'s Dormant Starships, the first in lane order first, buried or not
/// (R1839003). R3539000 (S+ #80 The Last Voyage): the hulls a random launch picks from.
pub fn dormant_starships_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    // R2249000: one standing in a backrow zone, or beneath a backrow pile, counts too.
    side.units
        .iter()
        .flatten()
        .flatten()
        .chain(side.backrow.iter().flatten())
        .chain(side.backrow_piles.iter().flatten().flatten())
        .filter(|card| is_dormant_starship(card))
        .collect()
}

/// R1852000, R1852005: `player`'s Dormant Starship, the first in lane order, buried or not (R1839003).
pub fn dormant_starship_of(state: &GameState, player: PlayerId) -> Option<&CardInstance> {
    dormant_starships_of(state, player).into_iter().next()
}

/// R1852005 (#137 Starfleet Commander's "If you have a Dormant Starship", which read "If you are
/// building a ship" until the release): whether `player` has a Dormant Starship.
pub fn building_a_ship(state: &GameState, player: PlayerId) -> bool {
    dormant_starship_of(state, player).is_some()
}

/// R1852005: the pieces a Starship holds, oldest first; none for a card that is not one.
pub fn starship_pieces_of(card: &CardInstance) -> Vec<StarshipPieceRecord> {
    card.starship
        .as_ref()
        .map(|memory| memory.pieces.clone())
        .unwrap_or_default()
}

/// R1852005 (#137.4 Space Doctrine's "the launched Starship"): `player`'s launched Starship on the
/// field — the one launched last, when they have several.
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

/// R2521000: the definition a dead piece's copy is a fresh card of, the piece it was printed as: a fusion
/// (`CardDef.ingredients`) is its last ingredient, the card the Fuse kept (an Equip's host, the one R1852001
/// reads the keyword off), walked the same way; a card that is no fusion is its own definition, so a host
/// that is a piece by a grant or a lend (R1878001, R1878003) still fuses as itself.
fn base_piece_def(state: &GameState, def_id: &str) -> String {
    let kept = crate::catalog::find_def(Some(state), def_id)
        .and_then(|def| def.ingredients.as_ref())
        .and_then(|specs| specs.last());
    match kept {
        Some(kept) => base_piece_def(state, &kept.def_id),
        None => def_id.to_string(),
    }
}

/// R1852000, R2521000: the copy of a dead piece that fuses: a fresh card in no pile, owned by the player
/// whose Starship it joins (R2618000), of the base definition (`base_piece_def`), read off `snapshot`, the
/// card as it stood before it died (R89). It carries of what R57's library copy carries its Radiant face, a
/// token's X/X (`statsOverride`, `armorOverride`, its printed face, R175) and its language (R1300), never its
/// tuning (a Buff, Nerf or Upgrade, B3.4, was the dead card's), so the piece fuses with its printed numbers.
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

/// R2249000: where `player`'s new Dormant Starship goes, and whether it stacks: the middle first, the
/// backrow before the unit row, an open zone before an empty Locked one (a summon enters a Locked zone,
/// R688); with every zone of both rows taken, on top of their lane-3 unit zone, Locked or not (R1852000).
fn starship_zone(state: &GameState, player: PlayerId) -> (ZoneSlot, bool) {
    let in_order = |row: Row| {
        STARSHIP_LANE_ORDER
            .into_iter()
            .map(move |lane| ZoneSlot { player, row, lane })
    };
    let rows = [Row::Backrow, Row::Units];
    let open = rows
        .iter()
        .flat_map(|row| in_order(*row))
        .find(|slot| is_open(state, *slot));
    let locked = || {
        rows.iter()
            .flat_map(|row| in_order(*row))
            .find(|slot| takes_move(state, *slot))
    };
    match open.or_else(locked) {
        Some(slot) => (slot, false),
        None => (
            ZoneSlot {
                player,
                row: Row::Units,
                lane: STARSHIP_FULL_ROW_LANE,
            },
            true,
        ),
    }
}

/// R1852000: summon `player` a Dormant Starship, standing in a backrow zone as a Flying Unit does
/// (R1081000). `None`, with nothing made, when no catalog holds it (until the set ships) or the zone is
/// held for a Reborn return (R64).
fn summon_dormant_starship(sink: &mut EngineSink<'_>, player: PlayerId) -> Option<String> {
    crate::catalog::find_def(Some(&*sink.state), DORMANT_STARSHIP_DEF_ID)?;
    let (slot, stack) = starship_zone(sink.state, player);
    if !crate::zones::is_reserved(sink.state, slot) {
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

/// R1852000–R1852002: a Starship Piece died (`snapshot` is the card as it stood, R89): a copy of it, its base
/// version (`piece_copy`, R2521000), fuses into the Dormant Starship of the player whose graveyard it entered
/// (R1852002), who controlled it as it died and owns it from then on (R2618000), summoning one first if they
/// have none. The fusion is R77's with the Starship kept (its zone, Dormant status and memory), the copy on
/// the face it was on (R469), and the Starship is never made a piece by it (R1852001). Its memory and
/// `starshipFused` name the base definition. Nothing happens when the Starship cannot be had, or when the
/// fusion would pass `FUSED_CARDS_CAP` (R874000).
pub fn fuse_dead_piece(sink: &mut EngineSink<'_>, snapshot: &CardInstance) {
    let owner = snapshot.controller;
    let ship_id = match dormant_starship_of(sink.state, owner) {
        Some(ship) => ship.id.clone(),
        None => match summon_dormant_starship(sink, owner) {
            Some(id) => id,
            None => return,
        },
    };
    fuse_copy_into(sink, &ship_id, snapshot, false);
}

/// R3539001, R3539004: a copy of `snapshot`'s base version fuses into the Dormant Starship `ship_id`,
/// the Starship kept, the copy on the face it was on (R469), the Starship never made a piece by it
/// (R1852001). `fresh` when the effect fusing it has just made the ship (`FuseArgs::fresh`, R4353003,
/// R5344000): an Immutable piece fused before it then refuses no later piece of that effect. Nothing
/// happens when the ship is gone, or when the fusion would pass `FUSED_CARDS_CAP` (R874000).
fn fuse_copy_into(sink: &mut EngineSink<'_>, ship_id: &str, snapshot: &CardInstance, fresh: bool) {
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
    // R2521000: the memory and the event name the base definition the copy is of.
    let base_def_id = copy.def_id.clone();
    let record = StarshipPieceRecord {
        def_id: base_def_id.clone(),
        radiant: if copy.radiant { Some(true) } else { None },
    };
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
    });
}

/// R1882008 (Stinkyscape #151's "fuse 4 random Starship Pieces into your Dormant Starship"): a fresh
/// card of `def_id`, on its printed base face, fuses as a dead piece's copy does.
pub fn fuse_fresh_piece(sink: &mut EngineSink<'_>, player: PlayerId, def_id: &str) {
    let fresh = new_instance(sink.state, def_id, player, Zone::Gone { player });
    fuse_dead_piece(sink, &fresh);
}

/// R3539001, R3539004: a fresh card of `def_id`, owned by the ship's controller, fuses into the
/// Dormant Starship `ship_id` as a dead piece's copy does, on its Radiant face when `radiant`.
/// `ship_made` when the effect fusing it has just made the ship, a summon's or a launch's hull: the
/// pieces it fuses all go in, though one of them made the hull Immutable (R5344000). Nothing happens
/// when the ship is gone.
pub fn fuse_fresh_piece_into(
    sink: &mut EngineSink<'_>,
    ship_id: &str,
    def_id: &str,
    radiant: bool,
    ship_made: bool,
) {
    let Some(ship) = find_instance(sink.state, ship_id) else {
        return;
    };
    let owner = ship.controller;
    let mut fresh = new_instance(sink.state, def_id, owner, Zone::Gone { player: owner });
    fresh.radiant = radiant;
    fuse_copy_into(sink, ship_id, &fresh, ship_made);
}

/// The mirror of `base_piece_def`: the definition of a fused card's hull — the card the others were
/// fused into, its first ingredient (R3539001: the Terminus Starships a launch picks from by hull).
/// A card that is no fusion is its own definition.
pub fn hull_def_of(state: &GameState, def_id: &str) -> String {
    let kept = crate::catalog::find_def(Some(state), def_id)
        .and_then(|def| def.ingredients.as_ref())
        .and_then(|specs| specs.first());
    match kept {
        Some(kept) => hull_def_of(state, &kept.def_id),
        None => def_id.to_string(),
    }
}

/// R3539001: where a made Starship goes — the first open zone of `player`'s backrow, middle first,
/// then of their unit row the same way (`STARSHIP_LANE_ORDER`), else the first empty Locked one in
/// that order, since a summon enters a Locked zone (R688, R5380001). Never a pile. `None` when every
/// zone of both rows is taken.
pub fn open_starship_zone(state: &GameState, player: PlayerId) -> Option<ZoneSlot> {
    let in_order = || {
        [Row::Backrow, Row::Units].into_iter().flat_map(move |row| {
            STARSHIP_LANE_ORDER
                .into_iter()
                .map(move |lane| ZoneSlot { player, row, lane })
        })
    };
    in_order().find(|slot| is_open(state, *slot)).or_else(|| {
        // R3554000: the hole's lane is no entry zone, open or Locked alike (`first_entry_zone`).
        in_order().find(|slot| takes_move(state, *slot) && !crate::geometry::in_hole(state, *slot))
    })
}

/// R3539004 (S+ #157 Phantom Shipyard): at the start of `player`'s turn, each of their Dormant
/// Starships that prints the yard fuses in one random Starship Piece — a Radiant one on a Radiant
/// card — drawn from the match rng. No draw when they hold no yard (R129).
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

/// R1852006: the least "your Starship launch costs (N)" `player` holds now, if any.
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

/// R1852006: what `player`'s launch costs now — the least "your Starship launch costs (N)" they hold,
/// else `STARSHIP_LAUNCH_COST`. Never below 0.
pub fn launch_cost(state: &GameState, player: PlayerId) -> i32 {
    least_launch_mod(state, player)
        .unwrap_or(STARSHIP_LAUNCH_COST)
        .max(0)
}

/// R3539000 (S+ #155 The Far Vagabond, S+ #80 The Last Voyage): what a launch by hand of `card`
/// costs its controller, or nothing when it has no launch by hand. A hull the card that made it
/// priced (`StarshipMemory.price`) launches for it, or for "launch costs (N)" when that is lower;
/// a `no_hand_launch` hull has no launch by hand; anything else launches for `launch_cost`.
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

/// R1852003: a Dormant Starship's one ability, "Activate: pay (4) to launch", priced for its controller
/// now (R1852006, R3539000), which awakens it. `subsystems::activate` runs the launch (`pay_launch`),
/// so its own list is empty. `None` for a hull with no launch by hand (R3539000).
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

/// R1852003: whether an activation is a Dormant Starship's launch.
pub fn is_launch(card: &CardInstance, ability: &str) -> bool {
    ability == STARSHIP_LAUNCH_ABILITY && is_dormant_starship(card)
}

/// R1852003, R1852006: once the launch is paid, every "your Starship launch costs (N)" `player` holds is
/// spent, and the Starship awakens, which launches it (`launch`).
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

/// R1852004: the names a Starship may take — those whose tag it holds when there are any (a tagged
/// name is preferred, and appears only on a Starship with its tag), else those that suit any ship.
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

/// R1852003: a hull awakened (`slumber::awaken_card`, already reported as `awakened`) launches: it takes
/// a random name (R1852004), and its fused Cries fire as a triggered Cry does, its controller choosing
/// (R467). Its fused "When launched" triggers answer `starshipLaunched` once the Cries are done (R113:
/// work drains before the trigger queue moves). R3038001: it takes no keyword; it holds the Starship
/// tag, which the layers read as Flying and Ranged (R3038000).
pub fn launch(sink: &mut EngineSink<'_>, instance_id: &str) {
    let Some(card) = find_instance(sink.state, instance_id).cloned() else {
        return;
    };
    if card.starship.is_none() || card.zone.z() != ZoneName::Field {
        return;
    }
    let tags = crate::query::tags_of(sink.state, &card);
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
    if let Some(launched) = find_instance(sink.state, instance_id).cloned() {
        crate::cry_trigger::trigger_cry_of(sink, &launched, controller);
    }
}

/// R1852003: whether `event` is the launch of the card the trigger runs on.
fn launches_self(ctx: &crate::script::EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::StarshipLaunched { instance_id, .. }
            if ctx.self_.as_ref().is_some_and(|this| &this.id == instance_id)
    )
}

/// §6.2 "When launched" (R1852003): the trigger a Starship Piece prints, answering only the
/// `starshipLaunched` of the Starship it is fused into. The check is in `run` as well as in `when`, which
/// a queued trigger reads as it resolves (R2271000): a piece on the field, or a Starship launched before,
/// answers no later launch.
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

/// R1852007: whether a Stack card played onto `base` is exiled before it resolves (`base` is a Dormant
/// Starship), the one exception to R1839003.
pub fn exiles_stacked_play(base: &CardInstance) -> bool {
    is_dormant_starship(base)
}
