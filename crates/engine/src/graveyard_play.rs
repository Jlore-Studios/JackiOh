//! Graveyard plays (docs/classic-sets.md B5 E11, R454): permissions, the plays `legal_actions` offers, §10.5
//! step 1's refusal and Classic #74's Plague Token payment. R3560001: `graveyardPrice` grants its card the
//! play (S+ #120).
//!
//! A permission is a field card saying so (Classic #28, #74, #90's reward L), asked through
//! `Script.graveyard_play`. Flashback (R783012, R783013) is self-granted, any type at any price in mana, and
//! spent by a play only it allows.
//!
//! Otherwise it is a play: it leaves the graveyard at §10.5 step 4, with a hand card's choices (R81, R90),
//! R65's prices and its Cry (R1).

use serde::{Deserialize, Serialize};

use crate::config::{FLASHBACK_MIN_PRICE, MIN_PLAGUE_PAYMENT, PLAGUE_TOKEN_MANA};
use crate::layers::AuraTable;
use crate::script::EngineSink;
use crate::script::{GraveyardPlayPermission, HookArgs};
use crate::state::{CardInstance, EngineError, GameState};
use crate::texts::Feature;
use crate::wire::{CardType, CounterKind, GameEvent, KeywordKind, PlayerId, Zone};

/// The play action's `plague`.
pub use crate::wire::PlagueSpend;

/// A permission and the card on the field granting it.
#[derive(Clone, Debug, PartialEq)]
pub struct GraveyardGrant {
    pub source: CardInstance,
    pub permission: GraveyardPlayPermission,
}

/// How a play pays besides mana: a graveyard play's Plague Counters (R454).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayPayment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plague: Option<PlagueSpend>,
}

/// E11: every permission from each card acting on the player's side (R446, R1824000), in `zones::acting_on`'s
/// order. None from a Vanilla (R115), a card dormant under a Stack (§3.2, R13) or a face-down one (R1487000).
pub fn graveyard_grants_of(state: &GameState, player: PlayerId) -> Vec<GraveyardGrant> {
    let mut out: Vec<GraveyardGrant> = Vec::new();
    for source in crate::zones::acting_with(
        state,
        player,
        crate::zones::StandingAt::ItsLane,
        crate::texts::Feature::graveyard_play,
    ) {
        if source.controller != player || crate::preview::lasting_text_off(state, source) {
            continue;
        }
        let script = crate::scripts::script_of(state, source);
        let Some(hook) = script.graveyard_play.as_ref() else {
            continue;
        };
        for permission in hook(HookArgs {
            state,
            self_: source,
            radiant: source.radiant,
        }) {
            out.push(GraveyardGrant {
                source: source.clone(),
                permission,
            });
        }
    }
    out
}

/// Whether the card lies in the player's own graveyard, where E11 reaches.
pub fn in_own_graveyard(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    // By id: a price is often read off a copy carrying a probe's X or embiggen.
    matches!(card.zone, Zone::Graveyard { player: owner } if owner == player)
        && state.players[player]
            .graveyard
            .iter()
            .any(|held| held.id == card.id)
}

/// R783012: whether the card has Flashback now, through the layers (§10.4); gone once spent (R783013).
pub fn has_flashback(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, KeywordKind::Flashback)
}

/// The field's grants admitting this card's type.
fn field_admitting(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<GraveyardGrant> {
    let unit = crate::faces::card_type_of(state, card) == CardType::Unit;
    graveyard_grants_of(state, player)
        .into_iter()
        .filter(|grant| grant.permission.units != Some(true) || unit)
        .collect()
}

/// The field's grants, then the card's own Flashback (R783012): any type at any price, in mana.
fn admitting(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<GraveyardGrant> {
    let mut out = field_admitting(state, player, card);
    if has_flashback(state, card) {
        out.push(GraveyardGrant {
            source: card.clone(),
            permission: GraveyardPlayPermission::default(),
        });
    }
    if crate::scripts::declares(state, card, Feature::graveyard_price) {
        out.push(GraveyardGrant {
            source: card.clone(),
            permission: GraveyardPlayPermission::default(),
        });
    }
    out
}

/// R783013: whether this play spends Flashback: no field permission covers it as `why_graveyard_play_refused`
/// reads it. A Plague payment never does.
pub fn spends_flashback(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    price: i32,
    plague: Option<&PlagueSpend>,
) -> bool {
    has_flashback(state, card)
        && plague.is_none()
        && !field_admitting(state, player, card).iter().any(|grant| {
            grant.permission.plague != Some(true) && price >= grant.permission.min_price.unwrap_or(0)
        })
}

/// R4285000: at least FLASHBACK_MIN_PRICE when the play is Flashback's (printed or lent, R1869003), else
/// `price`. A field permission's play (C #28, C #74), `graveyardPrice` (R3560001) and a hand card take no
/// floor.
pub fn flashback_floor(state: &GameState, card: &CardInstance, price: i32) -> i32 {
    let player = card.zone.player();
    if in_own_graveyard(state, player, card)
        && crate::scripts::flags_of(state, card).graveyard_price.is_none()
        && spends_flashback(state, player, card, price, None)
    {
        price.max(FLASHBACK_MIN_PRICE)
    } else {
        price
    }
}

/// R4285000: the price before Flashback's floor, as a Plague permission's play spends no Flashback (a (0)
/// Flashback card stays unpayable by counters). `card` carries the play's X and embiggen.
pub fn plague_price(state: &GameState, card: &CardInstance, price: i32) -> i32 {
    price.min(crate::mana::play_cost_before_flashback_floor(state, card))
}

/// The price a grant's payment meets: `plague_price` for a Plague permission, else the play's.
fn price_for(grant: &GraveyardGrant, price: i32, plague_at: i32) -> i32 {
    if grant.permission.plague == Some(true) {
        plague_at
    } else {
        price
    }
}

/// R454, R65: whether a play may take this card from its graveyard now; it is then priced as a play
/// everywhere (R65).
pub fn playable_from_graveyard(state: &GameState, card: &CardInstance) -> bool {
    let player = card.zone.player();
    in_own_graveyard(state, player, card) && !admitting(state, player, card).is_empty()
}

/// `playable_from_graveyard` for all of `player`'s graveyard, its cards in order: the field's permissions
/// collected once, Flashback read through a sweep's table (#8928).
pub fn playable_in_graveyard<'a>(auras: &AuraTable<'a>, player: PlayerId) -> Vec<&'a CardInstance> {
    let state = auras.state();
    let graveyard = &state.players[player].graveyard;
    if graveyard.is_empty() {
        return Vec::new();
    }
    let grants = graveyard_grants_of(state, player);
    let any_type = grants.iter().any(|grant| grant.permission.units != Some(true));
    graveyard
        .iter()
        .filter(|card| matches!(card.zone, Zone::Graveyard { player: owner } if owner == player))
        .filter(|card| {
            any_type
                || (!grants.is_empty() && crate::faces::card_type_of(state, card) == CardType::Unit)
                || crate::scripts::declares(state, card, Feature::graveyard_price)
                || auras.unit_has(card, KeywordKind::Flashback)
        })
        .collect()
}

/// The Plague Counters on a card now (§6.3 Plague Counter).
fn plague_on(card: &CardInstance) -> i32 {
    card.counters.plague.unwrap_or(0)
}

/// R454: every way to pay this graveyard play: `{}` when a non-Plague permission admits it and mana covers
/// it, and per Plague permission each token count from MIN_PLAGUE_PAYMENT to what card and price allow.
/// R4285000: tokens meet `plague_price`, so `card` carries the play's X and embiggen.
pub fn graveyard_payments_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    price: i32,
) -> Vec<PlayPayment> {
    if !in_own_graveyard(state, player, card) {
        return Vec::new();
    }
    let grants = admitting(state, player, card);
    let plague_at = plague_price(state, card, price);
    // R1223, R3548004: a graveyard play may borrow too, or pay on infinite mana.
    let mut out: Vec<PlayPayment> = Vec::new();
    let priced: Vec<&GraveyardGrant> = grants
        .iter()
        .filter(|grant| price_for(grant, price, plague_at) >= grant.permission.min_price.unwrap_or(0))
        .collect();
    if priced.iter().any(|grant| grant.permission.plague != Some(true))
        && crate::credit::can_pay(state, player, price)
    {
        out.push(PlayPayment::default());
    }
    for grant in &priced {
        if grant.permission.plague != Some(true) {
            continue;
        }
        // Integer division (SURFACE §4.4.4); a negative price admits no token.
        let most = plague_on(&grant.source).min(plague_at.div_euclid(PLAGUE_TOKEN_MANA));
        let mut tokens = MIN_PLAGUE_PAYMENT;
        while tokens <= most {
            if crate::credit::can_pay(state, player, plague_at - tokens * PLAGUE_TOKEN_MANA) {
                out.push(PlayPayment {
                    plague: Some(PlagueSpend {
                        from: grant.source.id.clone(),
                        tokens,
                    }),
                });
            }
            tokens += 1;
        }
    }
    out
}

/// E11, R454: why this graveyard play is refused (§10.2), or `Ok`; mana is checked here as a Plague payment
/// changes it. R4285000: `card` carries the play's X and embiggen.
pub fn why_graveyard_play_refused(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    price: i32,
    plague: Option<&PlagueSpend>,
) -> Result<(), EngineError> {
    let grants = admitting(state, player, card);
    if grants.is_empty() {
        return Err(EngineError::new("you may not play that card from your graveyard"));
    }
    let plague_at = plague_price(state, card, price);
    let priced: Vec<&GraveyardGrant> = grants
        .iter()
        .filter(|grant| price_for(grant, price, plague_at) >= grant.permission.min_price.unwrap_or(0))
        .collect();
    if priced.is_empty() {
        // `grants` is not empty here, so the least is a number (SURFACE §4.4.4's Math.min guard).
        let least = grants
            .iter()
            .map(|grant| grant.permission.min_price.unwrap_or(0))
            .min()
            .unwrap_or(0);
        return Err(EngineError::new(format!(
            "a card played from your graveyard must cost ({least}) or more"
        )));
    }
    // R1223, R3548004: a graveyard play may borrow too, or pay on infinite mana.
    let Some(plague) = plague else {
        if !priced.iter().any(|grant| grant.permission.plague != Some(true)) {
            return Err(EngineError::new(
                "that card may only be played from your graveyard by spending Plague Counters",
            ));
        }
        if !crate::credit::can_pay(state, player, price) {
            return Err(EngineError::new(format!(
                "that card costs {price}, more than your mana"
            )));
        }
        return Ok(());
    };

    let Some(grant) = priced
        .iter()
        .find(|entry| entry.permission.plague == Some(true) && entry.source.id == plague.from)
    else {
        return Err(EngineError::new("those Plague Counters cannot pay for that card"));
    };
    if plague.tokens < MIN_PLAGUE_PAYMENT {
        return Err(EngineError::new(format!(
            "spend at least {MIN_PLAGUE_PAYMENT} Plague Counter"
        )));
    }
    if plague.tokens > plague_on(&grant.source) {
        return Err(EngineError::new("there are not that many Plague Counters there"));
    }
    if plague.tokens * PLAGUE_TOKEN_MANA > plague_at {
        return Err(EngineError::new("that is more Plague Counters than the price"));
    }
    if !crate::credit::can_pay(state, player, plague_at - plague.tokens * PLAGUE_TOKEN_MANA) {
        return Err(EngineError::new("the rest of the price is more than your mana"));
    }
    Ok(())
}

/// R1571000: the refusal for the payment the player would try: mana alone where a non-Plague permission or
/// none admits the price; else the most counters a Plague permission could spend, at least MIN_PLAGUE_PAYMENT
/// (first in lane order on ties). R4285000: `card` is the play's own.
pub fn why_graveyard_price_unpaid(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    price: i32,
) -> Option<String> {
    let grants = admitting(state, player, card);
    let plague_at = plague_price(state, card, price);
    let priced: Vec<&GraveyardGrant> = grants
        .iter()
        .filter(|grant| price_for(grant, price, plague_at) >= grant.permission.min_price.unwrap_or(0))
        .collect();
    let mut best: Option<(i32, &GraveyardGrant)> = None;
    if !priced.iter().any(|grant| grant.permission.plague != Some(true)) {
        for &grant in &priced {
            let tokens = plague_on(&grant.source).min(plague_at.div_euclid(PLAGUE_TOKEN_MANA));
            if best.is_none_or(|(most, _)| tokens > most) {
                best = Some((tokens, grant));
            }
        }
    }
    let spend = best.map(|(tokens, grant)| PlagueSpend {
        from: grant.source.id.clone(),
        tokens: tokens.max(MIN_PLAGUE_PAYMENT),
    });
    why_graveyard_play_refused(state, player, card, price, spend.as_ref())
        .err()
        .map(|error| error.message)
}

/// R454: the mana a play pays once its Plague Counters have paid their part.
pub fn mana_due(price: i32, plague: Option<&PlagueSpend>) -> i32 {
    (price - plague.map_or(0, |spend| spend.tokens) * PLAGUE_TOKEN_MANA).max(0)
}

/// R454, §10.5 step 2: remove a play's Plague Counters, reported as `counterChanged` with no `placed` (E19).
pub fn spend_plague_tokens(sink: &mut EngineSink, card: &CardInstance, tokens: i32) {
    let current =
        crate::state::find_instance(sink.state, &card.id).map_or_else(|| plague_on(card), plague_on);
    let next = (current - tokens.max(0)).max(0);
    if next == current {
        return;
    }
    if let Some(live) = crate::state::find_instance_mut(sink.state, &card.id) {
        live.counters.plague = if next == 0 { None } else { Some(next) };
    }
    sink.events.push(GameEvent::CounterChanged {
        instance_id: card.id.clone(),
        counter: CounterKind::Plague,
        value: next,
        placed: None,
    });
}
