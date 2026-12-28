//! Mana effects (§2.3). `prelude.rs` maps a card's bare `gain_mana`/`refresh_mana` to these, not
//! `crate::mana::gain_mana`.

use serde::{Deserialize, Serialize};

use crate::effects::targets::{PlayerSpec, player_of};
use crate::mana::{NEXT_REFRESH_MODIFIER_ID, mana_event, refresh_some_mana};
use crate::script::{Effect, EngineSink};
use crate::state::CardInstance;
use crate::wire::{GameEvent, PlayerId, opponent_of};

/// `gainMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// May take current above max (§2.3).
pub fn gain_mana(args: GainManaArgs) -> Effect {
    Effect::new("gainMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        crate::mana::gain_mana(side, args.amount);
        let event = mana_event(player, side);
        ctx.sink.events.push(event);
    })
}

/// `loseMaxMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoseMaxManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R8566015 (`loseMaxManaEachTurn` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_growth: Option<bool>,
}

/// R3569008 (S+ #82): "For the rest of the game lose N mana": the persistent max modifier falls by `amount`
/// (§2.3), max floored at 0. Current falls with it, empty crystals first, never below 0; no change, no
/// announcement.
pub fn lose_max_mana(args: LoseMaxManaArgs) -> Effect {
    Effect::new("loseMaxMana", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let (max_before, current_before) = (side.mana.max, side.mana.current);
        side.mana.perm_mod -= args.amount;
        side.mana.max = crate::mana::max_mana_for(side);
        let lost = (max_before - side.mana.max).max(0);
        let empty = (max_before - current_before).max(0);
        side.mana.current = (current_before - (lost - empty).max(0)).max(0);
        if side.mana.max != max_before || side.mana.current != current_before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// `setMaxMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetMaxManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R7767005 (VG #190's Payday Loan): "Set your max mana to N": the persistent max modifier moves by what takes
/// max to `amount` (§2.3, held to 0..=`MANA_CEILING`), so later crystals still come on top. Crystals gained
/// arrive empty; a fall takes current down to the new max, empty crystals first, as `loseMaxMana`.
pub fn set_max_mana(args: SetMaxManaArgs) -> Effect {
    Effect::new("setMaxMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let before = (side.mana.max, side.mana.current);
        let wanted = crate::mana::held_mana(args.amount);
        side.mana.perm_mod += wanted - crate::mana::max_mana_for(side);
        side.mana.max = crate::mana::max_mana_for(side);
        side.mana.current = side.mana.current.min(side.mana.max).max(0);
        if (side.mana.max, side.mana.current) != before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// R7767006 (VG #190's Payday Loan): "at the end of your turn reduce your max mana by N", for the rest of the
/// game: a `maxManaUpkeep` modifier (a badge, expiry `never`) that `turn` pays at each of the player's turn
/// ends, from the next one when made during a turn's end (an end-of-turn effect made then waits a turn).
pub fn lose_max_mana_each_turn(args: LoseMaxManaArgs) -> Effect {
    Effect::new("loseMaxManaEachTurn", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let from_turn = (ctx.sink.state.phase == crate::wire::Phase::End).then_some(ctx.sink.state.turn);
        crate::modifiers::add_modifier(
            &mut ctx.sink,
            player,
            crate::state::ModifierExpiry::Never,
            crate::state::ModifierKind::MaxManaUpkeep {
                amount: args.amount,
                from_turn,
                no_growth: args.no_growth.filter(|stops| *stops),
            },
        );
    })
}

/// `refreshMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RefreshManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// §6.3 Refresh, R364: give back up to `amount` spent mana, up to max; nothing given, nothing announced.
pub fn refresh_mana(args: RefreshManaArgs) -> Effect {
    Effect::new("refreshMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let before = side.mana.current;
        refresh_some_mana(side, args.amount);
        if side.mana.current != before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// `nextTurnMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NextTurnManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// Hinder and Efficiency Dividend: change a player's next refresh, floored at 0 (§2.3). §6.3 Mana: a badge
/// (R169) under `NEXT_REFRESH_MODIFIER_ID` while not 0, announced by `modifierChanged` (here or as
/// `turn::start_turn` spends it); 0 announces nothing.
pub fn next_turn_mana(args: NextTurnManaArgs) -> Effect {
    Effect::new("nextTurnMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_next_turn_mana(&mut ctx.sink, player, args.amount);
    })
}

/// `nextTurnMana`'s rider on `player`, outside an effect list.
fn add_next_turn_mana(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    let side = &mut sink.state.players[player];
    let before = side.mana.next_turn_mod;
    side.mana.next_turn_mod += amount;
    if side.mana.next_turn_mod == before {
        return;
    }
    let added = side.mana.next_turn_mod != 0;
    sink.events.push(GameEvent::ModifierChanged {
        player,
        modifier_id: NEXT_REFRESH_MODIFIER_ID.to_string(),
        added,
    });
}

/// R6216002: the Overload a card running gained text pays by its own number under `overloadKey`.
pub fn pay_gained_overload(sink: &mut EngineSink<'_>, card: &CardInstance, player: PlayerId) {
    let Some(key) = crate::subsystems::unit_text::gained_overload_key(card) else {
        return;
    };
    if crate::params::param_decl_of(sink.state, &card.def_id, key).is_none() {
        return;
    }
    let amount = crate::params::param_value(sink.state, Some(card), key, Default::default());
    add_next_turn_mana(sink, player, -amount);
}

/// R8341006: pay each Overload enchantment the card carries, once, as it resolves (R5382004).
pub fn pay_enchanted_overload(sink: &mut EngineSink<'_>, card: &CardInstance, player: PlayerId) {
    if crate::play_choices::overload_waived_on(card) {
        return;
    }
    let amount: i32 = crate::enchantments::enchantments_of(card)
        .iter()
        .map(|entry| match entry {
            crate::wire::Enchantment::Overload { amount } => *amount,
            _ => 0,
        })
        .sum();
    if amount > 0 {
        add_next_turn_mana(sink, player, -amount);
    }
}

/// `changeMaxMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChangeMaxManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R3538006 (S+ #95): `amount` onto the persistent max modifier, max recomputed (§2.3) and a loss taken off
/// current too, never below 0, as `move_mana_crystals` does; no change, no announcement.
pub fn change_max_mana(args: ChangeMaxManaArgs) -> Effect {
    Effect::new("changeMaxMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let before = (side.mana.max, side.mana.current);
        side.mana.perm_mod += args.amount;
        side.mana.max = crate::mana::max_mana_for(side);
        let lost = (before.0 - side.mana.max).max(0);
        side.mana.current = (side.mana.current - lost).max(0);
        if (side.mana.max, side.mana.current) != before {
            let event = crate::mana::mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// `raiseManaCap`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RaiseManaCapArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R5237003 (FvH #18): "Your mana cap rises by N for the rest of the game": `mana_cap_bonus` rises by
/// `amount` (§2.3, `mana::mana_cap_of`), max recomputed now, crystals earned past the old cap arriving empty;
/// with no ceiling (R7372001). 0 or less does nothing; no change, no announcement.
pub fn raise_mana_cap(args: RaiseManaCapArgs) -> Effect {
    Effect::new("raiseManaCap", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        side.mana_cap_bonus = Some(side.mana_cap_bonus.unwrap_or(0) + args.amount);
        let before = side.mana.max;
        side.mana.max = crate::mana::max_mana_for(side);
        if side.mana.max != before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// R1854003: "Steal your enemy's mana crystals" (Stinkyscape #7) by `mana::move_mana_crystals`, kept past the
/// cap (R4331001); each changed side is announced.
pub fn steal_mana_crystals() -> Effect {
    steal_mana_crystals_with(crate::mana::CrystalGain::PastTheCap)
}

/// R767000: the steal through v0.6.9c (R1854003), capped, for The Greatest Heist's kept script.
pub fn steal_mana_crystals_to_cap() -> Effect {
    steal_mana_crystals_with(crate::mana::CrystalGain::ToTheCap)
}

/// `stealSomeManaCrystals`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StealSomeManaCrystalsArgs {
    /// How many (IA #135: 1, Radiant 2).
    pub count: i32,
}

/// R4590002 (IA #135): "Steal N of your opponent's mana crystals" by
/// `mana::move_some_mana_crystals_filled`, kept past the cap (R4331001); each changed side is announced.
pub fn steal_some_mana_crystals(args: StealSomeManaCrystalsArgs) -> Effect {
    steal_some_with(args, true)
}

/// R5382002 (FvH #152): `steal_some_mana_crystals`, the stolen crystals arriving empty.
pub fn steal_some_empty_mana_crystals(args: StealSomeManaCrystalsArgs) -> Effect {
    steal_some_with(args, false)
}

fn steal_some_with(args: StealSomeManaCrystalsArgs, filled: bool) -> Effect {
    Effect::new("stealSomeManaCrystals", move |ctx| {
        let thief = ctx.controller;
        let victim = opponent_of(thief);
        let (lost, gained) =
            crate::mana::move_some_mana_crystals_filled(ctx.sink.state, thief, victim, args.count, filled);
        if lost > 0 {
            let event = mana_event(victim, &ctx.sink.state.players[victim]);
            ctx.sink.events.push(event);
        }
        if gained > 0 {
            let event = mana_event(thief, &ctx.sink.state.players[thief]);
            ctx.sink.events.push(event);
        }
    })
}

fn steal_mana_crystals_with(gain: crate::mana::CrystalGain) -> Effect {
    Effect::new("stealManaCrystals", move |ctx| {
        let thief = ctx.controller;
        let victim = opponent_of(thief);
        let (lost, gained) = crate::mana::move_mana_crystals(ctx.sink.state, thief, victim, gain);
        if lost > 0 {
            let event = mana_event(victim, &ctx.sink.state.players[victim]);
            ctx.sink.events.push(event);
        }
        if gained > 0 {
            let event = mana_event(thief, &ctx.sink.state.players[thief]);
            ctx.sink.events.push(event);
        }
    })
}

/// `spendExtraMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SpendExtraManaArgs {
    pub amount: i32,
}

/// R9663053 (VG+ #12): the controller spends `amount` more mana on the card being played, as its price was paid
/// (`credit::pay_mana`: credit reached last, R1223; infinite mana pays none, R3548004). A script offers no more
/// than `credit::spendable_mana`.
pub fn spend_extra_mana(args: SpendExtraManaArgs) -> Effect {
    Effect::new("spendExtraMana", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = ctx.controller;
        let before = ctx.sink.state.players[player].mana.current;
        let borrowed = crate::credit::pay_mana(ctx.sink.state, player, args.amount);
        let taken = before - ctx.sink.state.players[player].mana.current + borrowed;
        let changed = crate::mana::mana_event(player, &ctx.sink.state.players[player]);
        ctx.sink.events.push(changed);
        crate::mana::push_mana_spent(&mut ctx.sink, player, taken, crate::wire::ManaSpentFor::Play);
    })
}
