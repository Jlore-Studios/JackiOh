//! R1956001: the root card that generated a Created card (R943), so the client dresses it as its owner's copy
//! of that card (R1655000). Presentation only (CLAUDE.md rule 7): no rule reads it, the hash leaves it out,
//! only the owner is told it. A rule's mint, a fused card and a card given away record nothing.
//!
//! R4672001: the same verbs record each Created card's maker for the game record: the minting card itself and
//! its face.
//!
//! R8748000: each record also holds who could read the maker as it made the card, the seats whose view names
//! it (`CardView.maker`). Fixed at the mint: nothing the maker does later adds or takes a reader.

use crate::script::EffectContext;
use crate::state::{CardInstance, GameState, MakerRecord, find_instance};
use crate::wire::{GameEvent, PLAYER_IDS, PlayerId, ZoneName};

/// Record the card running `ctx`'s script (R127) as `card`'s generator; R4672001: and as its maker.
pub fn record_generator(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    record_maker(ctx, &card.id);
    let (owner, root) = match (&ctx.self_, &ctx.def_id) {
        (Some(maker), _) => (maker.owner, root_of(ctx.state, maker)),
        (None, Some(def_id)) => (ctx.controller, def_id.clone()),
        (None, None) => return,
    };
    record(ctx.state, owner, root, card);
}

/// Record `maker`'s root as `card`'s generator if `card` is its owner's and the root a catalog card.
/// R4672001: and as its maker.
pub fn record_generator_of(state: &mut GameState, maker: &CardInstance, card: &CardInstance) {
    record_maker_of(state, maker, &card.id);
    let root = root_of(state, maker);
    record(state, maker.owner, root, card);
}

/// R4672001: the card running `ctx`'s script (R127), on its face, made `card_id`. The first record stands.
/// R5696000: under a granted ability, the card that granted it, on the grant's face. R8748000: with its
/// readers.
pub fn record_maker(ctx: &mut EffectContext<'_>, card_id: &str) {
    let Some((card, radiant)) = crate::grants::granter_of(ctx).or_else(|| {
        ctx.self_
            .as_ref()
            .map(|maker| maker.def_id.clone())
            .or_else(|| ctx.def_id.clone())
            .map(|card| (card, ctx.radiant))
    }) else {
        return;
    };
    if ctx.state.makers.contains_key(card_id) {
        return;
    }
    let readers = readers_of_running(ctx);
    ctx.state.makers.insert(
        card_id.to_string(),
        MakerRecord {
            card,
            radiant,
            readers,
        },
    );
}

/// R4672001: `maker`, on the face it has, made `card_id`.
pub fn record_maker_of(state: &mut GameState, maker: &CardInstance, card_id: &str) {
    if state.makers.contains_key(card_id) {
        return;
    }
    let record = MakerRecord {
        card: maker.def_id.clone(),
        radiant: maker.radiant,
        readers: seats_that(|viewer| reads_maker(state, maker, viewer)),
    };
    state.makers.insert(card_id.to_string(), record);
}

fn seats_that(reads: impl Fn(PlayerId) -> bool) -> Vec<PlayerId> {
    PLAYER_IDS.into_iter().filter(|&viewer| reads(viewer)).collect()
}

/// R8748000: may `viewer` read the live `maker` where it lies? A card under a pile (R13), nobody.
fn reads_maker(state: &GameState, maker: &CardInstance, viewer: PlayerId) -> bool {
    !crate::zones::is_buried(state, maker) && crate::view_for::lies_open_to(state, maker, viewer)
}

/// R8748000: who may read the card running `ctx`: where it lies now, or where it lay in the open as its script
/// began (a Unit whose Death returned it to a hand). A resolving start counts only while the card still
/// resolves, since a face-down announce (R448) is forgotten once it leaves. With neither, its controller alone.
/// R5696000: under a grant, the wearer's readers, who are shown the granter's text (`UnitView.grants`).
fn readers_of_running(ctx: &EffectContext<'_>) -> Vec<PlayerId> {
    let state: &GameState = ctx.sink.state;
    let Some(running) = &ctx.self_ else {
        return vec![ctx.controller];
    };
    let live = find_instance(state, &running.id).filter(|live| live.def_id == running.def_id);
    // `is_buried` calls any card its zone no longer holds buried, so only the live card is asked.
    let began_in_the_open = matches!(
        running.zone.z(),
        ZoneName::Field | ZoneName::Graveyard | ZoneName::Exile
    ) && !live.is_some_and(|live| crate::zones::is_buried(state, live));
    if live.is_none() && !began_in_the_open {
        return vec![ctx.controller];
    }
    seats_that(|viewer| {
        live.is_some_and(|live| reads_maker(state, live, viewer))
            || (began_in_the_open && crate::view_for::lies_open_to(state, running, viewer))
    })
}

fn record(state: &mut GameState, owner: PlayerId, root: String, card: &CardInstance) {
    if owner != card.owner || crate::catalog::find_def(None, &root).is_none() {
        return;
    }
    state.generators.insert(card.id.clone(), root);
}

/// R2089000: the seat running `ctx` made `card_id`; when it went to another seat, its last event names the
/// maker as `creator` for the game record (§9.11). No rule or view reads it. R4672001: also records the
/// maker.
pub fn credit_creator(ctx: &mut EffectContext<'_>, card_id: &str) {
    record_maker(ctx, card_id);
    let creator = ctx.controller;
    let controller = find_instance(ctx.sink.state, card_id).map(|card| card.controller);
    for event in ctx.sink.events.iter_mut().rev() {
        let (receiver, slot) = match event {
            GameEvent::AddedToHand {
                player,
                instance_id,
                creator: slot,
                ..
            }
            | GameEvent::ShuffledIn {
                player,
                instance_id,
                creator: slot,
                ..
            } if instance_id == card_id => (Some(*player), slot),
            GameEvent::Transformed {
                new_instance_id,
                creator: slot,
                ..
            } if new_instance_id == card_id => (controller, slot),
            _ => continue,
        };
        if receiver.is_some_and(|receiver| receiver != creator) {
            *slot = Some(creator);
        }
        return;
    }
}

/// R227: a Created card with a fresh face-down id keeps its generator (R419), and R4672001 its maker.
pub fn rename_generator(state: &mut GameState, from: &str, to: &str) {
    if let Some(root) = state.generators.shift_remove(from) {
        state.generators.insert(to.to_string(), root);
    }
    if let Some(maker) = state.makers.shift_remove(from) {
        state.makers.insert(to.to_string(), maker);
    }
}

/// The generator a card's own generator recorded, or the card's own definition.
fn root_of(state: &GameState, maker: &CardInstance) -> String {
    state
        .generators
        .get(&maker.id)
        .cloned()
        .unwrap_or_else(|| maker.def_id.clone())
}

/// `card`'s generator for `viewer`: only their own card's (§14.2).
pub fn generator_shown_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<String> {
    if card.owner != viewer {
        return None;
    }
    state.generators.get(&card.id).cloned()
}

/// R8748000: the card that made `card`, for a `viewer` who could read it as it did; `None` says no more than
/// that the card is Created. `card` is one the viewer may read.
pub fn maker_shown_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<String> {
    if card.created != Some(true) {
        return None;
    }
    let maker = state.makers.get(&card.id)?;
    maker.readers.contains(&viewer).then(|| maker.card.clone())
}
