//! Exile, Bounce, Discard, Counter and a plain move to the graveyard (§6.3, §3.2, §2.4, R11, R12, R16, R78,
//! R448, R3044000). Zone changes go through `zones.rs`; each sweep (§3.1) uses its single-card helper.

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use crate::announce::{innermost_live_announce, is_announce_live, mark_countered};
use crate::draw::add_to_hand;
use crate::echo::exile_on_landing;
use crate::effects::targets::{
    BoardScope, PlayerSpec, TargetSpec, adjacent_permanents_to_aimed, cards_in_scope_aimed, instance_of,
    player_of,
};
use crate::mana::{cost_where_it_stands, is_x_cost, price_paid};
use crate::ownership::take_into_hand;
use crate::plague::reachable_permanents_on_field;
use crate::query::zone_cards;
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{CardInstance, find_instance, find_instance_mut};
use crate::wire::TargetAim;
use crate::wire::{CounteredTo, GameEvent, PlayerId, Tag, Zone, ZoneName, opponent_of};
use crate::zones::{OffFieldZone, exile_to_pile, is_unit_token, move_to_zone, report_graveyard_landing};

/// §6.3 Exile of one card: counted on reaching the pile (R55); a unit token ceases (R11), reported.
fn exile_card(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    if card.zone.z() == ZoneName::Exile || crate::zones::cant_be_exiled(ctx.state, card) {
        return;
    }
    // R178: a resolving Spell's "exile this" sets §10.5 step 7's landing, kept through text and Echo (§6.2).
    let is_self = ctx.self_.as_ref().is_some_and(|me| me.id == card.id);
    // R3806000: a set Spell's "exile this" sets its reveal's landing, so it stays set under Paranoia.
    if is_self && find_instance(ctx.state, &card.id).is_some_and(crate::alt_play::resolving_at_set) {
        return;
    }
    if card.zone.z() == ZoneName::Resolving && is_self {
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            exile_on_landing(live);
        }
        return;
    }

    exile_to_pile(ctx, card.clone());
}

/// §6.3 Bounce to its controller's hand as theirs (R12, R15, R171, R747), reset (R78); tokens vanish (R11), a
/// full hand burns (§2.4).
pub fn bounce_card(ctx: &mut EngineSink<'_>, card: &CardInstance) {
    if card.zone.z() == ZoneName::Hand {
        return;
    }

    let mut card = card.clone();
    // R747, R12: only a field card has another controller, read before the R78 reset.
    if card.zone.z() == ZoneName::Field {
        let kept = crate::recursion_log::kept(ctx.state);
        crate::origin::note_origin(kept, &mut card);
        card.owner = card.controller;
        if let Some(live) = find_instance_mut(ctx.state, &card.id) {
            crate::origin::note_origin(kept, live);
            live.owner = live.controller;
        }
    }
    let token = is_unit_token(ctx.state, &card);
    let event = GameEvent::Bounced {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        owner: card.owner,
    };

    if token {
        // R11: it ceases, reaching no hand or cap.
        move_to_zone(ctx.state, &mut card, OffFieldZone::Hand, Default::default());
        ctx.events.push(event);
        return;
    }

    ctx.events.push(event);
    add_to_hand(ctx, &mut card);
}

/// `exile`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileArgs {
    pub target: TargetSpec,
}

/// §6.3 Exile: to the exile pile from anywhere, no Death.
pub fn exile(args: ExileArgs) -> Effect {
    Effect::new("exile", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        exile_card(ctx, &card);
    })
}

/// `exileRandomFrom`'s zone.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ExileRandomZone {
    Field,
    Hand,
    Library,
    Graveyard,
}

/// `exileRandomFrom`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileRandomFromArgs {
    pub player: PlayerSpec,
    pub from: ExileRandomZone,
    #[serde(default)]
    pub count: i32,
}

/// MD-D27 (Meditative #69): `count` random cards of `player`'s zone (face-down too, never Dormant, R4322000).
pub fn exile_random_from(args: ExileRandomFromArgs) -> Effect {
    Effect::new("exileRandomFrom", move |ctx| {
        let player = player_of(ctx, args.player);
        let ids: Vec<String> = match args.from {
            ExileRandomZone::Field => reachable_permanents_on_field(ctx.state, player)
                .iter()
                .filter(|card| card.controller == player)
                .map(|card| card.id.clone())
                .collect(),
            ExileRandomZone::Hand => ctx.state.players[player]
                .hand
                .iter()
                .map(|card| card.id.clone())
                .collect(),
            ExileRandomZone::Library => ctx.state.players[player]
                .library
                .iter()
                .map(|card| card.id.clone())
                .collect(),
            ExileRandomZone::Graveyard => ctx.state.players[player]
                .graveyard
                .iter()
                .map(|card| card.id.clone())
                .collect(),
        };
        let mut picks = ctx.sink.rng.shuffle(&ids);
        picks.truncate(args.count.max(0) as usize);
        for id in &picks {
            if let Some(card) = find_instance(ctx.state, id).cloned() {
                exile_card(ctx, &card);
            }
        }
    })
}

/// §6.3 Exile over a scope, in `cards_in_scope` order; `excludeSelf` spares the running card (#100).
pub fn exile_all(args: BoardScope) -> Effect {
    Effect::new("exileAll", move |ctx| {
        // MD-B1, R940: harmful: a tribal scope passes an immune card.
        let cards: Vec<CardInstance> = cards_in_scope_aimed(ctx, &args, TargetAim::Harm)
            .into_iter()
            .collect();
        for card in &cards {
            exile_card(ctx, card);
        }
    })
}

/// R1870001 (Stinkyscape #4.1): `exile_all` taking Stack piles whole, pass by pass, until `seen` finds
/// nothing new, so one that stays (Dormant, R1839000) cannot loop it.
pub fn exile_all_piles(args: BoardScope) -> Effect {
    Effect::new("exileAllPiles", move |ctx| {
        let mut seen: IndexSet<String> = IndexSet::new();
        loop {
            let fresh: Vec<CardInstance> = cards_in_scope_aimed(ctx, &args, TargetAim::Harm)
                .into_iter()
                .filter(|card| seen.insert(card.id.clone()))
                .collect();
            if fresh.is_empty() {
                break;
            }
            for card in &fresh {
                exile_card(ctx, card);
            }
        }
    })
}

/// `exileBoard`'s arguments; `player` defaults to "self".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileBoardArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R3539002 (S+ #80): exile `player`'s whole side: unit piles top first, then the backrow, its piles and
/// carried Units; Dormant cards too (R1839000), unreachable ones spared (R940). No rng draw.
pub fn exile_board(args: ExileBoardArgs) -> Effect {
    Effect::new("exileBoard", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        // A snapshot: exiling uncovers cards beneath.
        let side = &ctx.state.players[player];
        let mut ids: Vec<String> = Vec::new();
        for pile in side.units.iter().flatten() {
            for card in pile {
                ids.push(card.id.clone());
            }
        }
        for card in side.backrow.iter().flatten() {
            ids.push(card.id.clone());
        }
        for card in side.backrow_piles.iter().flatten().flatten() {
            ids.push(card.id.clone());
        }
        for card in side.carried.iter().flatten().flatten() {
            ids.push(card.id.clone());
        }
        for id in ids {
            let Some(card) = find_instance(ctx.state, &id).cloned() else {
                continue;
            };
            if card.zone.z() != ZoneName::Field {
                continue;
            }
            // Dormant goes; unreachable is spared (R940).
            if !crate::slumber::is_slumbering(&card) && crate::restrictions::unaffected_by(ctx, &card) {
                continue;
            }
            exile_to_pile(ctx, card);
        }
    })
}

/// `exileNamed`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileNamedArgs {
    /// Names with any of these letters, either case.
    pub letters: String,
    /// Cards with any of these tags (`query::tags_of`) are spared.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spare_tags: Vec<Tag>,
}

/// R3567000 (S+ #4): exile every card on both sides whose name holds any of `letters`: fields (as
/// `exile_board` walks), then off-field zones in R135's order, one exile each (R55). Spared: the running
/// card, `spare_tags`, unreachable field cards (R940); Dormant cards go (R3539002).
pub fn exile_named(args: ExileNamedArgs) -> Effect {
    Effect::new("exileNamed", move |ctx| {
        let wanted: Vec<char> = args.letters.to_lowercase().chars().collect();
        let named = |name: &str| {
            let name = name.to_lowercase();
            wanted.iter().any(|letter| name.contains(*letter))
        };
        // A snapshot: exiling uncovers cards beneath.
        let mut ids: Vec<String> = Vec::new();
        for player in [ctx.controller, opponent_of(ctx.controller)] {
            let side = &ctx.state.players[player];
            for pile in side.units.iter().flatten() {
                for card in pile {
                    ids.push(card.id.clone());
                }
            }
            for card in side.backrow.iter().flatten() {
                ids.push(card.id.clone());
            }
            for card in side.backrow_piles.iter().flatten().flatten() {
                ids.push(card.id.clone());
            }
            for card in side.carried.iter().flatten().flatten() {
                ids.push(card.id.clone());
            }
        }
        for player in [ctx.controller, opponent_of(ctx.controller)] {
            for zone in EXILE_ZONE_ORDER {
                for card in zone_cards(ctx.state, player, zone.pile()) {
                    ids.push(card.id);
                }
            }
        }
        let me = ctx.self_.as_ref().map(|card| card.id.clone());
        for id in ids {
            if me.as_deref() == Some(id.as_str()) {
                continue;
            }
            let Some(card) = find_instance(ctx.state, &id).cloned() else {
                continue;
            };
            if !named(&crate::catalog::def_of(Some(ctx.state), &card.def_id).name) {
                continue;
            }
            if crate::query::tags_of(ctx.state, &card)
                .iter()
                .any(|tag| args.spare_tags.contains(tag))
            {
                continue;
            }
            if card.zone.z() == ZoneName::Field {
                // Dormant goes; unreachable is spared (R940).
                if !crate::slumber::is_slumbering(&card) && crate::restrictions::unaffected_by(ctx, &card) {
                    continue;
                }
                exile_to_pile(ctx, card);
            } else {
                exile_card(ctx, &card);
            }
        }
    })
}

/// `exileAdjacentTo`'s arguments: the target and its neighbours' scope.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileAdjacentToArgs {
    pub target: TargetSpec,
    #[serde(flatten)]
    pub scope: BoardScope,
}

/// §3.1 Adjacent exile: lanes N-1 and N+1 on the target's side and row (R2198003), unit-zone stackers too
/// (R4665000).
pub fn exile_adjacent_to(args: ExileAdjacentToArgs) -> Effect {
    Effect::new("exileAdjacentTo", move |ctx| {
        let cards: Vec<CardInstance> =
            adjacent_permanents_to_aimed(ctx, &args.target, &args.scope, TargetAim::Harm)
                .into_iter()
                .collect();
        for card in &cards {
            exile_card(ctx, card);
        }
    })
}

// Exile from off-field zones, by cost (§6.3, R26, R66, R135)

/// The zones a sweep exiles from.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ExileZone {
    Library,
    Hand,
    Graveyard,
}

impl ExileZone {
    /// Its off-field pile.
    fn pile(self) -> OffFieldZone {
        match self {
            ExileZone::Library => OffFieldZone::Library,
            ExileZone::Hand => OffFieldZone::Hand,
            ExileZone::Graveyard => OffFieldZone::Graveyard,
        }
    }
}

/// R135's order, and §8 #94's.
pub const EXILE_ZONE_ORDER: &[ExileZone] = &[ExileZone::Library, ExileZone::Hand, ExileZone::Graveyard];

/// `CostFilter.parity`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum CostParity {
    Odd,
    Even,
}

/// Cost NOW (R65, R66): `cost_where_it_stands` (R9456000), as `query_cost` misses `costMod` and library
/// discounts (R66).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CostFilter {
    /// Current cost parity (#94, R26).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parity: Option<CostParity>,
    /// An exact current cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<i32>,
    /// R831014: a current cost of at most this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_cost: Option<i32>,
    /// R66: X-cost cards are exempt, R65 reading one out of play as 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exempt_x_cost: Option<bool>,
    /// For kept scripts only (R767000): reads the price paid for a field card, as before R9456000.
    #[serde(skip)]
    pub price_paid: bool,
}

/// Whether a card passes, read as the effect applies (R66).
pub(crate) fn matches_cost(ctx: &EffectContext<'_>, card: &CardInstance, filter: &CostFilter) -> bool {
    if filter.exempt_x_cost == Some(true) && is_x_cost(ctx.state, card) {
        return false;
    }
    let cost = if filter.price_paid {
        price_paid(ctx.state, card)
    } else {
        cost_where_it_stands(ctx.state, card)
    };
    if let Some(wanted) = filter.cost
        && cost != wanted
    {
        return false;
    }
    if let Some(most) = filter.max_cost
        && cost > most
    {
        return false;
    }
    if filter.parity == Some(CostParity::Odd) && cost % 2 == 0 {
        return false;
    }
    if filter.parity == Some(CostParity::Even) && cost % 2 != 0 {
        return false;
    }
    true
}

/// `exileMatching`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileMatchingArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zones: Option<Vec<ExileZone>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(flatten)]
    pub filter: CostFilter,
}

/// §6.3 Exile by cost (§8 #94) from off-field zones in `EXILE_ZONE_ORDER` (R135), each its own exile (R55).
pub fn exile_matching(args: ExileMatchingArgs) -> Effect {
    Effect::new("exileMatching", move |ctx| {
        let owner = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let zones: Vec<ExileZone> = args.zones.clone().unwrap_or_else(|| EXILE_ZONE_ORDER.to_vec());
        // R66: read once (R65), then exiled one by one, lest a cost counting exiles (#100, R55) flip midway.
        let mut matching: Vec<CardInstance> = Vec::new();
        for zone in zones {
            let pile: Vec<CardInstance> = zone_cards(ctx.state, owner, zone.pile()).into_iter().collect();
            for card in pile {
                if matches_cost(ctx, &card, &args.filter) {
                    matching.push(card);
                }
            }
        }
        for card in &matching {
            exile_card(ctx, card);
        }
    })
}

/// `bounce`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BounceArgs {
    pub target: TargetSpec,
    /// R4589008 (IA #103): added to the bounced card's `costMod` in hand (R174), not a ceased or burned one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    /// R5681002: the price `cost_mod` raises to at most (R1704003's cap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod_up_to: Option<i32>,
    /// R5865654 (VG #14): made Radiant once in the hand, as `cost_mod` lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// §6.3 Bounce to the controller's hand (R747).
pub fn bounce(args: BounceArgs) -> Effect {
    Effect::new("bounce", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        bounce_card(ctx, &card);
        let held = find_instance(ctx.state, &card.id)
            .filter(|live| live.zone.z() == ZoneName::Hand)
            .cloned();
        if let (Some(true), Some(held)) = (args.radiant, held) {
            crate::effects::radiant::make_radiant(ctx, &held);
        }
        if let Some(amount) = args.cost_mod {
            let amount = match (args.cost_mod_up_to, find_instance(ctx.state, &card.id)) {
                (Some(cap), Some(live)) => {
                    let own = crate::numbers::own_cost(ctx.state, live).map(|own| own + amount);
                    amount - crate::effects::add_to_hand::raise_past_cap(own, amount, cap)
                }
                _ => amount,
            };
            crate::effects::cost::price_in_hand(ctx, &card.id, amount);
        }
    })
}

/// R9994007 (VG #115): Bounce a card on the field, by id, its `costOverride` in the hand then `cost`.
pub fn bounce_costing(instance_id: &str, cost: i32) -> Effect {
    let instance_id = instance_id.to_string();
    Effect::new("bounce", move |ctx| {
        let Some(card) = crate::effects::targets::instance_on_its_stay(ctx, &instance_id) else {
            return;
        };
        bounce_card(ctx, &card);
        crate::effects::cost::override_in_hand(ctx, &card.id, cost);
    })
}

/// §6.3 Bounce over a scope, in `cards_in_scope` order; unit tokens cease (§3.2, R11).
pub fn bounce_all(args: BoardScope) -> Effect {
    Effect::new("bounceAll", move |ctx| {
        // MD-B1, R940: harmful, as in `exile_all`.
        let cards: Vec<CardInstance> = cards_in_scope_aimed(ctx, &args, TargetAim::Harm)
            .into_iter()
            .collect();
        for card in &cards {
            bounce_card(ctx, card);
        }
    })
}

/// `sendToGraveyard`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SendToGraveyardArgs {
    pub target: TargetSpec,
}

/// R3044000: a field card "goes to the graveyard" by a plain move: no `destroyed`, Death, Reborn or death
/// count (R55), Indestructible no help. It lands as a dying card would (R2618000; B5 E5, R460); a unit token
/// ceases (R11). Off the field, nothing moves.
pub fn send_to_graveyard(args: SendToGraveyardArgs) -> Effect {
    Effect::new("sendToGraveyard", move |ctx| {
        let Some(mut card) = instance_of(ctx, &args.target) else {
            return;
        };
        if card.zone.z() != ZoneName::Field {
            return;
        }
        let moved = move_to_zone(ctx.state, &mut card, OffFieldZone::Graveyard, Default::default());
        let landed = find_instance(ctx.state, &card.id).cloned().unwrap_or(card);
        report_graveyard_landing(ctx, &landed, moved);
    })
}

/// One card hand to GY, with §10.3's events: a price or rule discard (R450, R637), unguarded (R800).
pub fn discard_from_hand(ctx: &mut EngineSink<'_>, card: &CardInstance) {
    discard_card(ctx, card, false);
}

/// R3536001: a Temporary discard, reported `by_temporary` so a card can evolve in its graveyard.
pub fn discard_by_temporary(ctx: &mut EngineSink<'_>, card: &CardInstance) {
    discard_card(ctx, card, true);
}

/// R800: whether a guard (`draw::discard_guarded`) stops it: nothing moves, no rng drawn (R129),
/// `discardPrevented` public.
fn guard_stops(ctx: &mut EngineSink<'_>, player: PlayerId, count: i32) -> bool {
    if count <= 0 || !crate::draw::discard_guarded(ctx.state, player) {
        return false;
    }
    ctx.events.push(GameEvent::DiscardPrevented { player, count });
    true
}

fn discard_card(ctx: &mut EngineSink<'_>, card: &CardInstance, by_temporary: bool) {
    if card.zone.z() != ZoneName::Hand {
        return;
    }

    let mut card = card.clone();
    let moved = move_to_zone(ctx.state, &mut card, OffFieldZone::Graveyard, Default::default());
    ctx.events.push(GameEvent::Discarded {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        owner: card.owner,
        by_temporary: by_temporary.then_some(true),
    });
    // R11: a unit token reaches no graveyard; B5 E5: a replaced move reports where.
    report_graveyard_landing(ctx, &card, moved);
    // R2250001: a discarded Resource pays its player its Credits.
    crate::resources::pay_resource_credits(ctx, card.owner, &card);
}

/// `discard`'s arguments; target defaults to the first chosen.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscardArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// §6.3 Discard of a named card, R16's choice a prompted selection.
pub fn discard(args: DiscardArgs) -> Effect {
    Effect::new("discard", move |ctx| {
        let spec = args.target.clone().unwrap_or(TargetSpec::Chosen { index: None });
        let Some(card) = instance_of(ctx, &spec) else {
            return;
        };
        if let Zone::Hand { player } = card.zone
            && guard_stops(ctx, player, 1)
        {
            return;
        }
        discard_card(ctx, &card, false);
    })
}

/// `discardRandom`'s arguments; `count` defaults to 1, `player` to "self".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscardRandomArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R8487000: the better draw of a luck roll. Absent, the discard reads no luck and draws once a card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky_prefers: Option<LuckyPrefers>,
}

/// R8487000: which hand card a Lucky `discardRandom` keeps as the better of its draws.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum LuckyPrefers {
    /// A card that casts when discarded (`discard_cast::casts_on_discard`) over one that does not.
    CastsOnDiscard,
}

/// §6.3 Discard at random (R16); a guarded hand (R800) loses nothing. R8487000: with `luckyPrefers` each
/// card is drawn at the source's net luck (§6.1) and the better draw kept; without it, no luck is read.
pub fn discard_random(args: DiscardRandomArgs) -> Effect {
    Effect::new("discardRandom", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let count = args.count.unwrap_or(1).max(0);
        let reach = count.min(ctx.state.players[player].hand.len() as i32);
        if guard_stops(ctx, player, reach) {
            return;
        }
        let Some(prefers) = args.lucky_prefers else {
            discard_random_cards(ctx, player, count);
            return;
        };
        // Net luck as `lucky_on` reads it, its controller's Luck (R987) added at the roll, as R5414000's.
        let lucky = ctx
            .live_self()
            .map_or(0, |card| crate::query::lucky_on(&*ctx.sink.state, card))
            + crate::query::luck_of(&*ctx.sink.state, ctx.controller);
        discard_random_lucky(ctx, player, count, lucky, prefers);
    })
}

/// `count` random hand cards to the graveyard; also the Activate cost (R384), unguarded (R800).
pub fn discard_random_cards(ctx: &mut EngineSink<'_>, player: PlayerId, count: i32) {
    discard_random_lucky(ctx, player, count, 0, LuckyPrefers::CastsOnDiscard);
}

/// R8487000: each of `count` cards is `Rng::lucky(lucky, pick, better)` over the hand. At net luck 0 that is
/// one `pick`, exactly the plain discard's single draw.
fn discard_random_lucky(
    ctx: &mut EngineSink<'_>,
    player: PlayerId,
    count: i32,
    lucky: i32,
    prefers: LuckyPrefers,
) {
    for _ in 0..count {
        if ctx.state.players[player].hand.is_empty() {
            return;
        }
        let state = &*ctx.state;
        let hand = &state.players[player].hand;
        let wins = |card: &CardInstance| match prefers {
            LuckyPrefers::CastsOnDiscard => crate::discard_cast::casts_on_discard(state, card),
        };
        // The earlier draw stands on a tie; below 0 the helper keeps the worse (R5236020).
        let better = |kept: Option<CardInstance>, next: Option<CardInstance>| match (&kept, &next) {
            (Some(kept_card), Some(next_card)) if !wins(kept_card) && wins(next_card) => next,
            _ => kept,
        };
        let picked = ctx.rng.lucky(lucky, |rng| rng.pick(hand).cloned(), better);
        let Some(card) = picked else {
            return;
        };
        discard_card(ctx, &card, false);
    }
}

/// `discardHand`'s and `exileHand`'s arguments; `player` defaults to "self".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscardHandArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// §6.3 Discard of a whole hand, in hand order (R31). No rng draw: no choice (R16), and a draw would move
/// `rngCursor` (§10.7) and every replay hash.
pub fn discard_hand(args: DiscardHandArgs) -> Effect {
    Effect::new("discardHand", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        // A snapshot: `discard_card` splices the hand.
        let hand = ctx.state.players[player].hand.clone();
        if guard_stops(ctx, player, hand.len() as i32) {
            return;
        }
        for card in &hand {
            discard_card(ctx, card, false);
        }
    })
}

/// `exileHand`'s arguments.
pub type ExileHandArgs = DiscardHandArgs;

/// §6.3 Exile of a whole hand via `exile_card` (R55, R11, §3.2), no rng draw.
pub fn exile_hand(args: ExileHandArgs) -> Effect {
    Effect::new("exileHand", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let hand = ctx.state.players[player].hand.clone();
        for card in &hand {
            exile_card(ctx, card);
        }
    })
}

// Counter (B5 E1, E2; R448)

/// A countered card's landing: owner's graveyard, exile, or the counterer's hand as theirs (E2's steal).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum CounterDestination {
    Graveyard,
    Exile,
    Thief,
}

/// `counterPlay`'s arguments: `to` defaults to "graveyard", `target` to the innermost live announce.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CounterPlayArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<CounterDestination>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// B5 E1, R448: §6.3 Counter: the announced play never resolves or counts (§10.5 step 4), mana and Tributes
/// stay spent, a later Counter finds no card. `to: "thief"` is E2 (`ownership::take_into_hand`; a full hand
/// burns, §2.4); a unit-token card ceases (R11). `countered` goes first.
pub fn counter_play(args: CounterPlayArgs) -> Effect {
    Effect::new("counterPlay", move |ctx| {
        let record: Option<String> = match &args.target {
            None => innermost_live_announce(ctx.state).map(|record| record.instance_id.clone()),
            Some(target) => match instance_of(ctx, target) {
                Some(named) if is_announce_live(ctx.state, &named.id) => Some(named.id),
                _ => None,
            },
        };
        let Some(record) = record else {
            return;
        };
        let Some(card) = find_instance(ctx.state, &record).cloned() else {
            return;
        };
        let Zone::Resolving { player } = card.zone else {
            return;
        };
        if !mark_countered(ctx.state, &card.id) {
            return;
        }

        let to = args.to.unwrap_or(CounterDestination::Graveyard);
        let thief = ctx.controller;
        let token = is_unit_token(ctx.state, &card);
        let lands = if token {
            CounteredTo::Gone
        } else {
            match to {
                CounterDestination::Thief => {
                    if crate::query::room_in(ctx.state, thief, OffFieldZone::Hand) == 0 {
                        CounteredTo::Graveyard
                    } else {
                        CounteredTo::Hand
                    }
                }
                CounterDestination::Exile => CounteredTo::Exile,
                CounterDestination::Graveyard => CounteredTo::Graveyard,
            }
        };
        let by_instance_id = ctx.self_.as_ref().map(|me| me.id.clone());
        ctx.events.push(GameEvent::Countered {
            player,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            by_instance_id,
            to: lands,
        });

        let mut card = card;
        match to {
            CounterDestination::Thief => {
                take_into_hand(ctx, &card, thief);
            }
            CounterDestination::Exile => exile_card(ctx, &card),
            CounterDestination::Graveyard => {
                // B5 E5: its graveyard, or where a replacement sends it (R460).
                let moved = move_to_zone(ctx.state, &mut card, OffFieldZone::Graveyard, Default::default());
                report_graveyard_landing(ctx, &card, moved);
            }
        }
    })
}

/// `counter`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CounterArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// §6.3 Counter by its rules name: `counter_play` to the owner's graveyard (R448).
pub fn counter(args: CounterArgs) -> Effect {
    counter_play(CounterPlayArgs {
        to: Some(CounterDestination::Graveyard),
        target: args.target,
    })
}
