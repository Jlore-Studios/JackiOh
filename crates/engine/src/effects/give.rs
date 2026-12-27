//! Cards between the players' piles (docs/classic-sets.md B5 E16, E2), changing owner for good
//! (`crate::ownership`), the taker's hand cap burning the overflow (§2.4). A deck swap is R73's; field cards:
//! R1185003, `take_to_hand`.

use serde::{Deserialize, Serialize};

use crate::draw::shuffle_into_library;
use crate::effects::choose::{LibraryFilter, matches_library_filter};
use crate::effects::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::ownership::{LibraryEnd, TakenTo, change_owner, draw_from_library_of, take_into_hand};
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{PlayerId, Selection, Zone, ZoneName, opponent_of};
use crate::zones::{OffFieldZone, live_or, move_to_zone, report_graveyard_landing};

/// A taken card's riders (`costOverride`, `costMod`, Radiant face). As with `addToHand`, the face goes first
/// (R74: Radiant wherever it ends), the price only in hand, a burned card being plain (R4).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TakenRiders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

fn take_with(ctx: &mut EffectContext<'_>, card: &CardInstance, taker: PlayerId, riders: &TakenRiders) {
    let mut card = card.clone();
    if riders.radiant == Some(true) {
        if let Some(live) = find_instance_mut(ctx.sink.state, &card.id) {
            live.radiant = true;
        }
        card.radiant = true;
    }
    if !matches!(take_into_hand(ctx, &card, taker), Some(TakenTo::Hand)) {
        return;
    }
    if let Some(live) = find_instance_mut(ctx.sink.state, &card.id) {
        if let Some(cost) = riders.cost_override {
            live.cost_override = Some(cost.max(0));
        }
        if let Some(amount) = riders.cost_mod {
            live.cost_mod += amount;
        }
    }
}

/// R7760011: `card` (in a deck or graveyard) to `taker`'s hand as theirs, Radiant when `radiant`, for
/// `disciple::add_wherever`.
pub fn take_wherever(card: CardInstance, taker: PlayerId, radiant: bool) -> Effect {
    Effect::new("takeWherever", move |ctx| {
        let riders = TakenRiders {
            radiant: radiant.then_some(true),
            ..TakenRiders::default()
        };
        take_with(ctx, &card, taker, &riders);
    })
}

/// Picked instance ids (`ctx.targets`), in offered order.
fn chosen_ids(ctx: &EffectContext<'_>) -> Vec<String> {
    ctx.targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .collect()
}

/// `giveFromHand`'s `cards`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum GiveFromHandCards {
    Chosen,
    Unchosen,
    All,
    Random,
}

/// `giveFromHand`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveFromHandArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cards: Option<GiveFromHandCards>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    /// R1140: ids instead of `cards`, those still in that hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<String>>,
    #[serde(flatten)]
    pub riders: TakenRiders,
}

/// B5 E16: cards from `from`'s hand (default the enemy's) to the other player, as theirs: `"unchosen"` the
/// rest after their pick, `"random"` `count` distinct (R60), `ids` (R1140). Snapshotted in hand order, so the
/// cap burns the last.
pub fn give_from_hand(args: GiveFromHandArgs) -> Effect {
    Effect::new("giveFromHand", move |ctx| {
        let from = player_of(ctx, args.from.unwrap_or(PlayerSpec::Enemy));
        let hand: Vec<CardInstance> = ctx.sink.state.players[from].hand.clone();
        let chosen = chosen_ids(ctx);
        let which = args.cards.unwrap_or(GiveFromHandCards::Chosen);
        let taken: Vec<CardInstance> = if let Some(ids) = &args.ids {
            hand.into_iter().filter(|card| ids.contains(&card.id)).collect()
        } else {
            match which {
                GiveFromHandCards::All => hand,
                GiveFromHandCards::Chosen => hand
                    .into_iter()
                    .filter(|card| chosen.contains(&card.id))
                    .collect(),
                GiveFromHandCards::Unchosen => hand
                    .into_iter()
                    .filter(|card| !chosen.contains(&card.id))
                    .collect(),
                GiveFromHandCards::Random => {
                    let count = args.count.unwrap_or(1).max(0) as usize;
                    ctx.sink.rng.shuffle(&hand).into_iter().take(count).collect()
                }
            }
        };
        for card in &taken {
            take_with(ctx, card, opponent_of(from), &args.riders);
        }
    })
}

/// `takeFromLibrary`'s `pick`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TakeFromLibraryPick {
    Random,
    Top,
    Bottom,
    Chosen,
}

/// `takeFromLibrary`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TakeFromLibraryArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<TakeFromLibraryPick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<LibraryFilter>,
    #[serde(flatten)]
    pub riders: TakenRiders,
}

/// B5 E2, E16: cards from `from`'s library to the other player's hand, as theirs (`"random"`: `count`
/// distinct, R60), `filter` narrowing as a library reveal does (R218); the owner learns only that cards left
/// (R466).
pub fn take_from_library(args: TakeFromLibraryArgs) -> Effect {
    Effect::new("takeFromLibrary", move |ctx| {
        let from = player_of(ctx, args.from.unwrap_or(PlayerSpec::Enemy));
        let filter = args.filter.clone().unwrap_or_default();
        let pool: Vec<CardInstance> = {
            let state = &*ctx.sink.state;
            state.players[from]
                .library
                .iter()
                .filter(|&card| matches_library_filter(state, card, &filter))
                .cloned()
                .collect()
        };
        let count = args.count.unwrap_or(1).max(0) as usize;
        let pick = args.pick.unwrap_or(TakeFromLibraryPick::Random);
        let chosen = chosen_ids(ctx);
        let taken: Vec<CardInstance> = match pick {
            TakeFromLibraryPick::Chosen => pool
                .into_iter()
                .filter(|card| chosen.contains(&card.id))
                .collect(),
            TakeFromLibraryPick::Top => pool.into_iter().take(count).collect(),
            TakeFromLibraryPick::Bottom => {
                let start = pool.len().saturating_sub(count);
                pool[start..].iter().rev().cloned().collect()
            }
            TakeFromLibraryPick::Random => ctx.sink.rng.shuffle(&pool).into_iter().take(count).collect(),
        };
        for card in &taken {
            take_with(ctx, card, opponent_of(from), &args.riders);
        }
    })
}

/// `stealToPiles`' argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StealToPilesArgs {
    /// How many from each pile.
    pub count: i32,
}

/// R9663075 (VG+ #14 Mysterious Portal): `count` random cards (R60) of the opponent's deck shuffled into the
/// controller's (R80's cap), then as many of their graveyard into the controller's graveyard, theirs for good
/// (E2). A deck card is hidden from the player who lost it (R466).
pub fn steal_to_piles(args: StealToPilesArgs) -> Effect {
    Effect::new("stealToPiles", move |ctx| {
        let thief = ctx.controller;
        let from = opponent_of(thief);
        let count = args.count.max(0) as usize;
        let library: Vec<CardInstance> = ctx.sink.state.players[from].library.clone();
        let decked: Vec<CardInstance> = ctx.sink.rng.shuffle(&library).into_iter().take(count).collect();
        for card in &decked {
            if !change_owner(&mut ctx.sink, card, thief) {
                continue;
            }
            let mut card = live_or(ctx.sink.state, card);
            let _ = shuffle_into_library(&mut ctx.sink, &mut card, true, None);
        }
        let graveyard: Vec<CardInstance> = ctx.sink.state.players[from].graveyard.clone();
        let buried: Vec<CardInstance> = ctx.sink.rng.shuffle(&graveyard).into_iter().take(count).collect();
        for card in &buried {
            if !change_owner(&mut ctx.sink, card, thief) {
                continue;
            }
            let mut card = live_or(ctx.sink.state, card);
            let moved = move_to_zone(
                ctx.sink.state,
                &mut card,
                OffFieldZone::Graveyard,
                Default::default(),
            );
            let landed = live_or(ctx.sink.state, &card);
            report_graveyard_landing(&mut ctx.sink, &landed, moved);
        }
    })
}

/// `drawFromOpponent`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DrawFromOpponentArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<LibraryEnd>,
    /// R8566001: the drawn card's discount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount: Option<i32>,
}

/// B5 E16: the controller's draw (cap, cast on draw, counters) from the other library, bottom by default, no
/// fatigue; one per effect, so a prompting cast on draw pauses the list (R113). R8566001: `discount`.
pub fn draw_from_opponent(args: DrawFromOpponentArgs) -> Effect {
    Effect::new("drawFromOpponent", move |ctx| {
        let drawer = ctx.controller;
        let from = player_of(ctx, PlayerSpec::Enemy);
        let end = args.end.unwrap_or(LibraryEnd::Bottom);
        let library = &ctx.sink.state.players[from].library;
        let drawn = match end {
            LibraryEnd::Top => library.first(),
            LibraryEnd::Bottom => library.last(),
        }
        .map(|card| card.id.clone());
        let outcome = draw_from_library_of(ctx, drawer, from, end);
        let (Some(discount), Some(crate::draw::DrawOutcome::Drawn), Some(instance_id)) =
            (args.discount, outcome, drawn)
        else {
            return;
        };
        let price = crate::effects::set_cost_mod(crate::effects::SetCostModArgs {
            target: Some(TargetSpec::Instance { instance_id }),
            amount: -discount,
            in_hand_only: Some(true),
            return_price: None,
        });
        (price.apply)(ctx);
    })
}

/// `takeToHand`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TakeToHandArgs {
    pub target: TargetSpec,
    #[serde(flatten)]
    pub riders: TakenRiders,
}

/// R1185003 (M+ #24): `target`'s card goes to this controller's hand as theirs, leaving the field as a Bounce
/// does (R747, R78, R13; a token ceases, R11); a full hand burns it (§2.4).
pub fn take_to_hand(args: TakeToHandArgs) -> Effect {
    Effect::new("takeToHand", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        let taker = ctx.controller;
        if matches!(card.zone, Zone::Hand { player } if player == taker) || card.zone.z() == ZoneName::Gone {
            return;
        }
        take_with(ctx, &card, taker, &args.riders);
    })
}
