//! Jlore Jlards' verbs (§19, issue #10370): Valor, Prophet, Buys, the shop's piles and cards gained. Each does
//! nothing in a game of any other kind, but for `gain_currency`, which there is a plain `gain_mana`.

use serde::{Deserialize, Serialize};

use crate::catalog::def_of;
use crate::draw::{add_to_hand, put_into_library};
use crate::effects::choose::{ChooseModeArgs, StepData, choose_mode, chosen_options};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::jlards::glory::{change_prophet, change_valor};
use crate::jlards::shop::made_card;
use crate::jlards::{PileKind, is_jlards, report_buys, side_mut, valor_of};
use crate::ownership::LibraryEnd;
use crate::script::Effect;
use crate::wire::{GameEvent, opponent_of};
use crate::zones::{OffFieldZone, move_to_zone, report_graveyard_landing};

/// An amount, and whose; the card's controller by default.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct JlardsAmountArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// "Gain N mana" on a Currency card: mana that also counts as the turn's maximum, so a Refresh can give it back.
pub fn gain_currency(args: JlardsAmountArgs) -> Effect {
    Effect::new("gainCurrency", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        crate::jlards::turn::gain_currency(side, args.amount);
        let event = crate::mana::mana_event(player, side);
        ctx.sink.events.push(event);
    })
}

/// "Gain N Valor"; below 0, "Lose N Valor", never to less than 0.
pub fn gain_valor(args: JlardsAmountArgs) -> Effect {
    Effect::new("gainValor", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        change_valor(&mut ctx.sink, player, args.amount);
    })
}

/// `stealValor`'s arguments.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StealValorArgs {
    pub amount: i32,
}

/// "Steal N Valor": the enemy loses up to N, and the card's controller gains what they lost.
pub fn steal_valor(args: StealValorArgs) -> Effect {
    Effect::new("stealValor", move |ctx| {
        let thief = ctx.controller;
        let victim = opponent_of(thief);
        let taken = args.amount.clamp(0, valor_of(ctx.state, victim));
        change_valor(&mut ctx.sink, victim, -taken);
        change_valor(&mut ctx.sink, thief, taken);
    })
}

/// "Invoke N": gain N Prophet.
pub fn invoke(args: JlardsAmountArgs) -> Effect {
    Effect::new("invoke", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        change_prophet(&mut ctx.sink, player, args.amount.max(0));
    })
}

/// "+N Buys": this turn's, or, cast while the hand is drawn, the coming turn's.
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

/// "Your next purchase costs (N) less": adds up, and the turn's next purchase with mana spends all of it.
pub fn discount_next_buy(args: JlardsAmountArgs) -> Effect {
    Effect::new("discountNextBuy", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        if let Some(side) = side_mut(ctx.sink.state, player) {
            side.next_buy.discount = side.next_buy.discount.saturating_add(args.amount.max(0));
        }
    })
}

/// "Your next purchase goes to your hand": the turn's next one with mana.
pub fn next_buy_to_hand() -> Effect {
    Effect::new("nextBuyToHand", move |ctx| {
        let player = ctx.controller;
        if let Some(side) = side_mut(ctx.sink.state, player) {
            side.next_buy.to_hand = true;
        }
    })
}

/// `choosePile`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChoosePileArgs {
    pub step: String,
    /// The kinds offered; every pile by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<PileKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: StepData,
}

/// "Choose a pile" that holds copies, resuming at `step`, where `chosen_pile` reads it. Asks nothing with none.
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

/// The pile `choose_pile` got, by its id.
pub fn chosen_pile(ctx: &crate::script::EffectContext<'_>) -> Option<String> {
    chosen_options(ctx)
        .into_iter()
        .find(|id| crate::jlards::shop::pile_by_id(ctx.state, id).is_some())
}

/// `lockPile`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LockPileArgs {
    /// The pile's id; absent, the one `choose_pile` got.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pile: Option<String>,
    /// How many turns after this one it stays Locked, either player's: 1 is through the enemy's next turn.
    pub turns: i32,
}

/// "Lock a pile": neither player buys from it until its lock ends; a longer lock on it stays.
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

/// Where `gain_card` puts the card.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum GainTo {
    #[default]
    Graveyard,
    Hand,
    LibraryTop,
}

/// `gainCard`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainCardArgs {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// Whose deck it joins; the card's controller's by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default)]
    pub to: GainTo,
}

/// "Gain a card": a new one joins a deck, by its graveyard, its hand or the top of its library. No pile loses a
/// copy.
pub fn gain_card(args: GainCardArgs) -> Effect {
    Effect::new("gainCard", move |ctx| {
        if !is_jlards(ctx.state) {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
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
    })
}
