//! Hold a permanent beneath a card until that card leaves the field (R1850003; Stinkyscape #9, #135).
//!
//! A held card waits in `state.held`, its stay ended (R78, R174), until `card_on_card::release_held` summons
//! it at the state check after its holder leaves. R5347000: one held `at_death` returns only on its holder's
//! Death. Nothing face-down is held.
//!
//! R1865000: a hand card set aside the same way (Stinkyscape #112) comes back by `return_held_to_hand`.

use serde::{Deserialize, Serialize};

use crate::effects::summon::{SummonPlacement, summon_existing_card, summon_fresh};
use crate::effects::targets::{PlayerSpec, TargetSpec, instance_by_id_or_spec, player_of, self_on_its_stay};
use crate::effects::tune::{TuneDirection, tune_once};
use crate::script::{Effect, EngineSink};
use crate::state::{CardInstance, Exertion, HeldCard, find_instance, find_instance_mut};
use crate::wire::{GameEvent, ZoneName};

/// Whom it is summoned for: its controller when taken, or the holder's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum HoldRelease {
    #[default]
    ItsController,
    HoldersController,
    /// R5865851.
    ItsOwner,
}

/// A holder to summon (#135.1's Sack) for `player`, default the controller, at R64's placement.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NewHolder {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// `holdBeneath`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HoldArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<HoldRelease>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<NewHolder>,
    /// R5347000: only the holder's Death returns it; else it stays exiled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_death: Option<bool>,
    /// R9966002: it waits and comes back with what it had, healed. What does not come back is reset (R78).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_it_was: Option<bool>,
}

/// R1850003: take `target`'s face-up permanent off the field, beneath the running card or a summoned
/// `holder`, leaving as an exiled card does (no Death, R78's reset, its pile's next resuming); `held` follows
/// a new holder's `summoned`. A holder with no zone leaves it held by nothing, summoned back at the next
/// check.
pub fn hold_beneath(args: HoldArgs) -> Effect {
    Effect::new("holdBeneath", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, None, args.target.as_ref()) else {
            return;
        };
        let Some(card) = find_instance(ctx.state, &card.id).cloned() else {
            return;
        };
        if !crate::zones::acts_on_field(ctx.state, &card) || crate::preview::is_face_down(ctx.state, &card) {
            return;
        }
        let me = ctx.self_.as_ref().map(|me| me.id.clone());
        if me.as_deref() == Some(card.id.as_str()) {
            return;
        }
        let holds_itself = args.holder.is_none();
        if holds_itself
            && !me
                .as_deref()
                .and_then(|id| find_instance(ctx.state, id))
                .is_some_and(|me| crate::zones::acts_on_field(ctx.state, me))
        {
            return;
        }
        let holder_player = match &args.holder {
            Some(holder) => player_of(ctx, holder.player.unwrap_or(PlayerSpec::SelfSide)),
            None => ctx.controller,
        };
        let to = match args.release.unwrap_or_default() {
            HoldRelease::ItsController => card.controller,
            HoldRelease::HoldersController => holder_player,
            HoldRelease::ItsOwner => card.owner,
        };
        let token = crate::zones::is_unit_token(ctx.state, &card);
        let mut taken: CardInstance = card.clone();
        crate::zones::cease_to_exist(ctx.state, &mut taken);
        if args.as_it_was == Some(true) {
            forget_the_fight(&mut taken);
        } else {
            crate::zones::reset_instance(&mut taken);
        }
        let holder_id = match &args.holder {
            None => me.unwrap_or_default(),
            Some(holder) => {
                let at = SummonPlacement {
                    source_id: me,
                    ..SummonPlacement::default()
                };
                summon_fresh(ctx, &holder.def_id, holder_player, &at)
                    .map(|placed| placed.id)
                    .unwrap_or_default()
            }
        };
        ctx.events.push(GameEvent::Held {
            player: card.controller,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            holder_id: holder_id.clone(),
        });
        // R11: a unit token ceased as it left the field.
        if token {
            return;
        }
        let holder_mark = crate::stays::exit_mark(ctx.state);
        ctx.state.held.get_or_insert_with(Vec::new).push(HeldCard {
            holder_id,
            holder_mark,
            to,
            card: taken,
            exile_on_release: None,
            at_death: args.at_death.filter(|at_death| *at_death),
        });
    })
}

/// R9966002: what a stay did to a card and what it spent (R171) end with it; its gains, keywords and memory stay.
fn forget_the_fight(card: &mut CardInstance) {
    card.damage = 0;
    card.damaged_on_turn = None;
    card.last_damaged_by = None;
    card.marked_destroyed = None;
    card.marked_exiled = None;
    card.unpreventable_destroy = None;
    card.exertion = Exertion {
        attacked: false,
        switched: false,
        attacks: None,
    };
}

/// A held card that does not come back: exiled as its printed card (R78), even one held `as_it_was`.
pub fn exile_held(sink: &mut EngineSink<'_>, mut card: CardInstance) {
    crate::zones::reset_instance(&mut card);
    crate::zones::exile_to_pile(sink, card);
}

/// R5347000: S #135.1 Sack's Death: every card held `at_death` beneath the running card, in the order taken,
/// summoned for its returner at R64's placement, sick, no Cry (R1), or exiled with no zone, as
/// `card_on_card::release_held` does. The holder is off the field by its Death, so this reads no stay.
pub fn summon_held_beneath() -> Effect {
    Effect::new("summonHeldBeneath", move |ctx| {
        let Some(me) = ctx.self_.as_ref().map(|me| me.id.clone()) else {
            return;
        };
        let Some(held) = ctx.state.held.take() else {
            return;
        };
        let (mine, kept): (Vec<HeldCard>, Vec<HeldCard>) = held
            .into_iter()
            .partition(|entry| entry.holder_id == me && entry.at_death == Some(true));
        ctx.state.held = if kept.is_empty() { None } else { Some(kept) };
        for entry in mine {
            if summon_existing_card(ctx, &entry.card, entry.to).is_none() {
                exile_held(&mut ctx.sink, entry.card);
            }
        }
    })
}

/// `setAsideFromHand`'s argument (default the first chosen card).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetAsideArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// R1865000: take `target`'s hand card as it was (no reset), held beneath the running card on its stay until
/// `return_held_to_hand`, or exiled at the check after the holder leaves. In no pile, so both seats read it.
pub fn set_aside_from_hand(args: SetAsideArgs) -> Effect {
    Effect::new("setAsideFromHand", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, None, args.target.as_ref()) else {
            return;
        };
        let Some(card) = find_instance(ctx.state, &card.id).cloned() else {
            return;
        };
        if card.zone.z() != ZoneName::Hand {
            return;
        }
        let Some(me) = self_on_its_stay(ctx).filter(|me| crate::zones::acts_on_field(ctx.state, me)) else {
            return;
        };
        let token = crate::zones::is_unit_token(ctx.state, &card);
        let mut taken: CardInstance = card.clone();
        crate::zones::cease_to_exist(ctx.state, &mut taken);
        ctx.events.push(GameEvent::Held {
            player: card.owner,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            holder_id: me.id.clone(),
        });
        // R11: a unit token ceased as it left the hand.
        if token {
            return;
        }
        let holder_mark = crate::stays::exit_mark(ctx.state);
        ctx.state.held.get_or_insert_with(Vec::new).push(HeldCard {
            holder_id: me.id,
            holder_mark,
            to: card.owner,
            card: taken,
            exile_on_release: Some(true),
            at_death: None,
        });
    })
}

/// `returnHeldToHand`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReturnHeldArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrades: Option<i32>,
}

/// R1865000: every card held on the running card's stay, in the order taken, back to its returner's hand, its
/// price reset (R766) and set by `cost_override`, then Buffed `upgrades` times (B3.4); a full hand burns it
/// unbuffed (§2.4, R215). Nothing off its stay.
pub fn return_held_to_hand(args: ReturnHeldArgs) -> Effect {
    Effect::new("returnHeldToHand", move |ctx| {
        let Some(me) = self_on_its_stay(ctx).filter(|me| crate::zones::acts_on_field(ctx.state, me)) else {
            return;
        };
        let Some(held) = ctx.state.held.take() else {
            return;
        };
        let (mine, kept): (Vec<HeldCard>, Vec<HeldCard>) = held.into_iter().partition(|entry| {
            entry.holder_id == me.id
                && !crate::stays::left_field_after(ctx.state, entry.holder_mark, &entry.holder_id)
        });
        ctx.state.held = if kept.is_empty() { None } else { Some(kept) };
        for entry in mine {
            let mut card = entry.card;
            if let Some(cost) = args.cost_override {
                crate::zones::reset_price(&mut card);
                card.cost_override = Some(cost.max(0));
            }
            if crate::draw::add_to_hand(&mut ctx.sink, &mut card) != crate::draw::AddToHandOutcome::Hand {
                if let Some(burned) = find_instance_mut(ctx.state, &card.id) {
                    crate::zones::reset_instance(burned);
                }
                continue;
            }
            for _ in 0..args.upgrades.unwrap_or(0).max(0) {
                tune_once(ctx, &card, TuneDirection::Upgrade, true);
            }
        }
    })
}
