//! Jlore Jlards' verbs (§19). In any other game only `gain_currency` acts, as `gain_mana`.

use serde::{Deserialize, Serialize};

use crate::catalog::def_of;
use crate::draw::{add_to_hand, put_into_library};
use crate::effects::choose::{ChooseModeArgs, StepData, choose_mode, chosen_options};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::jlards::glory::{change_prophet, change_valor};
use crate::jlards::shop::{is_locked, made_card, price_for};
use crate::jlards::{Pile, PileKind, is_jlards, prophet_of, report_buys, side_mut, valor_of};
use crate::ownership::{LibraryEnd, take_into_hand};
use crate::script::Effect;
use crate::state::{CardInstance, GameState};
use crate::wire::{GameEvent, PlayerId, opponent_of};
use crate::zones::{OffFieldZone, move_to_zone, report_graveyard_landing};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct JlardsAmountArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// "Gain N mana" on a Currency card (§19.2).
pub fn gain_currency(args: JlardsAmountArgs) -> Effect {
    Effect::new("gainCurrency", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        crate::jlards::turn::gain_currency(side, args.amount);
        let event = crate::mana::mana_event(player, side);
        ctx.sink.events.push(event);
    })
}

/// "Gain N Valor"; below 0, "Lose N Valor".
pub fn gain_valor(args: JlardsAmountArgs) -> Effect {
    Effect::new("gainValor", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        change_valor(&mut ctx.sink, player, args.amount);
    })
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StealValorArgs {
    pub amount: i32,
}

pub fn steal_valor(args: StealValorArgs) -> Effect {
    Effect::new("stealValor", move |ctx| {
        let thief = ctx.controller;
        let victim = opponent_of(thief);
        let taken = args.amount.clamp(0, valor_of(ctx.state, victim));
        change_valor(&mut ctx.sink, victim, -taken);
        change_valor(&mut ctx.sink, thief, taken);
    })
}

pub fn invoke(args: JlardsAmountArgs) -> Effect {
    Effect::new("invoke", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        change_prophet(&mut ctx.sink, player, args.amount.max(0));
    })
}

pub fn gain_buys(args: JlardsAmountArgs) -> Effect {
    Effect::new("gainBuys", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let Some(side) = side_mut(ctx.sink.state, player) else {
            return;
        };
        side.buys = side.buys.saturating_add(args.amount).max(0);
        report_buys(&mut ctx.sink, player);
    })
}

pub fn discount_next_buy(args: JlardsAmountArgs) -> Effect {
    Effect::new("discountNextBuy", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        if let Some(side) = side_mut(ctx.sink.state, player) {
            side.next_buy.discount = side.next_buy.discount.saturating_add(args.amount.max(0));
        }
    })
}

pub fn next_buy_to_hand() -> Effect {
    Effect::new("nextBuyToHand", move |ctx| {
        let player = ctx.controller;
        if let Some(side) = side_mut(ctx.sink.state, player) {
            side.next_buy.to_hand = true;
        }
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChoosePileArgs {
    pub step: String,
    /// Every kind by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<PileKind>>,
    /// Only those the chooser has the price of now and that are not Locked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affordable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// "Choose a pile" that holds copies; `chosen_pile` reads it at `step`. Asks nothing with none.
pub fn choose_pile(args: ChoosePileArgs) -> Effect {
    Effect::new("choosePile", move |ctx| {
        let Some(jlards) = ctx.state.jlards.as_ref() else {
            return;
        };
        let offered: Vec<(String, String)> = jlards
            .piles
            .iter()
            .filter(|pile| pile.left > 0)
            .filter(|pile| args.kinds.as_ref().is_none_or(|kinds| kinds.contains(&pile.kind)))
            .filter(|pile| args.affordable != Some(true) || has_price_of(ctx.state, ctx.controller, pile))
            .map(|pile| {
                (
                    pile.id.clone(),
                    def_of(Some(&*ctx.state), &pile.def_id).name.clone(),
                )
            })
            .collect();
        if offered.is_empty() {
            return;
        }
        let asked = choose_mode(ChooseModeArgs {
            options: offered.iter().map(|(id, _)| id.clone()).collect(),
            step: args.step.clone(),
            prompt: Some(args.prompt.clone().unwrap_or_else(|| "Choose a pile".to_string())),
            data: args.data.clone(),
            by: None,
            labels: Some(offered.into_iter().collect()),
        });
        crate::resolve::apply_effects(&[asked], ctx);
    })
}

fn has_price_of(state: &GameState, player: PlayerId, pile: &Pile) -> bool {
    let held = match pile.kind {
        PileKind::Prophet => prophet_of(state, player),
        _ => state.players[player].mana.current,
    };
    !is_locked(state, pile) && price_for(state, player, pile, false) <= held
}

pub fn chosen_pile(ctx: &crate::script::EffectContext<'_>) -> Option<String> {
    chosen_options(ctx)
        .into_iter()
        .find(|id| crate::jlards::shop::pile_by_id(ctx.state, id).is_some())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LockPileArgs {
    /// The pile's id; absent, the one `choose_pile` got.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pile: Option<String>,
    /// 1 is through the enemy's next turn.
    pub turns: i32,
}

pub fn lock_pile(args: LockPileArgs) -> Effect {
    Effect::new("lockPile", move |ctx| {
        let Some(id) = args.pile.clone().or_else(|| chosen_pile(ctx)) else {
            return;
        };
        let through = ctx.state.turn + args.turns.max(0);
        let Some(pile) = ctx
            .sink
            .state
            .jlards
            .as_mut()
            .and_then(|jlards| jlards.piles.iter_mut().find(|pile| pile.id == id))
        else {
            return;
        };
        if pile.locked_through.is_some_and(|locked| locked >= through) {
            return;
        }
        pile.locked_through = Some(through);
        ctx.sink.events.push(GameEvent::PileLocked { pile: id, through });
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TakeFromPileArgs {
    /// The pile's id; absent, the one `choose_pile` got.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pile: Option<String>,
    pub copies: i32,
    /// If the pile is then empty, the enemy's copies in hand, library and graveyard are stolen too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steal_the_rest: Option<bool>,
}

/// "Take N copies from a pile" to the hand: nothing is bought (R10372001).
pub fn take_from_pile(args: TakeFromPileArgs) -> Effect {
    Effect::new("takeFromPile", move |ctx| {
        let player = ctx.controller;
        let Some(id) = args.pile.clone().or_else(|| chosen_pile(ctx)) else {
            return;
        };
        let Some(pile) = ctx
            .sink
            .state
            .jlards
            .as_mut()
            .and_then(|jlards| jlards.piles.iter_mut().find(|pile| pile.id == id))
        else {
            return;
        };
        let taken = args.copies.clamp(0, pile.left);
        pile.left -= taken;
        let emptied = taken > 0 && pile.left == 0;
        let def_id = pile.def_id.clone();
        for _ in 0..taken {
            let mut card = made_card(ctx.sink.state, &def_id, player, false);
            // The shop's own copy, as a bought one: not a Created card (R943).
            card.created = None;
            add_to_hand(&mut ctx.sink, &mut card);
        }
        if taken > 0 {
            // R10743000: the pile's outflow, so the fuzz holds the shop whole.
            ctx.sink.events.push(GameEvent::PileTaken {
                player,
                pile: id.clone(),
                def_id: def_id.clone(),
                copies: taken,
            });
        }
        if !emptied || args.steal_the_rest != Some(true) {
            return;
        }
        let enemy = &ctx.state.players[opponent_of(player)];
        let copies: Vec<CardInstance> = enemy
            .hand
            .iter()
            .chain(&enemy.library)
            .chain(&enemy.graveyard)
            .filter(|card| card.def_id == def_id)
            .cloned()
            .collect();
        for card in &copies {
            take_into_hand(&mut ctx.sink, card, player);
        }
    })
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum GainTo {
    #[default]
    Graveyard,
    Hand,
    LibraryTop,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainCardArgs {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default)]
    pub to: GainTo,
}

/// "Gain a card": a new one; no pile loses a copy.
pub fn gain_card(args: GainCardArgs) -> Effect {
    gain_cards(1, args)
}

/// "Gain N of a card": [`gain_card`], `count` times.
pub fn gain_cards(count: i32, args: GainCardArgs) -> Effect {
    Effect::new("gainCard", move |ctx| {
        if !is_jlards(ctx.state) {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        for _ in 0..count {
            let mut card = made_card(
                ctx.sink.state,
                &args.def_id,
                player,
                args.radiant.unwrap_or(false),
            );
            crate::generators::record_generator(ctx, &card);
            match args.to {
                GainTo::Graveyard => {
                    let landed = move_to_zone(
                        ctx.sink.state,
                        &mut card,
                        OffFieldZone::Graveyard,
                        Default::default(),
                    );
                    report_graveyard_landing(&mut ctx.sink, &card, landed);
                }
                GainTo::Hand => {
                    add_to_hand(&mut ctx.sink, &mut card);
                }
                GainTo::LibraryTop => {
                    put_into_library(&mut ctx.sink, &mut card, false, None, LibraryEnd::Top);
                }
            }
        }
    })
}
