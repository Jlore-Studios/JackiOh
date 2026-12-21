//! Stinkyscape #148 Alteran Reach's starscape map (#1847, R1847000–R1847002), unreached until Stinkyscape
//! ships (R1420); `tests/rules/starscape.rs` proves it.
//!
//! Each player's public map (R1847000), `PlayerState.starscape`, is absent until their first travel (D14),
//! shared by their cards and kept after. Charted once from the match rng and stored, so replays see the same
//! map. A travel (R1847001) takes a node's reward; the edge gives the named card (a full hand burns it,
//! §2.4). First travels each turn may be free (R1847002; R4154203: one base, two Radiant), via two abilities
//! `has` switches between (R752).
//!
//! R8566017: a map is dealt (`StarscapeChart::Dealt`): `STARSCAPE_DEALT_NODES` shuffled, each node before the
//! edge the Ancient Fleet once in `STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR`; Alteran Reach's travels are
//! "Activate 4", the free and the paid travel sharing their uses (`starscape_abilities_dealt`).

use crate::config::{
    STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR, STARSCAPE_CHART, STARSCAPE_CHART_BEFORE_5347,
    STARSCAPE_DEALT_NODES, STARSCAPE_EDGE_TRAVELS, STARSCAPE_REWARDS, STARSCAPE_TRAVEL_MANA,
};
use crate::effects::travel_starscape_with;
use crate::rng::Rng;
use crate::script::Effect;
use crate::script::{
    ActivationCost, ActivationDecl, ActivationUses, ConditionContext, HasHook, condition_hook, hook,
    read_hook,
};
use crate::state::GameState;
use crate::subsystems::activate::{ability_uses_this_turn, mark_ability_use};
use crate::wire::{PlayerId, StarscapeNodeView, StarscapeReward, StarscapeView};

/// R1847002: the paid travel's id.
pub const STARSCAPE_TRAVEL_ABILITY: &str = "travel";
/// R1847002: the free travel's id.
pub const STARSCAPE_FREE_TRAVEL_ABILITY: &str = "free-travel";

/// R1847000, R8566017: how a map is charted at its first travel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarscapeChart {
    /// R1847000, R5347010: each node before the edge drawn uniformly from the list (maps before #8566).
    Uniform(&'static [StarscapeReward]),
    /// R8566017: `STARSCAPE_DEALT_NODES` shuffled, each node the Ancient Fleet once in
    /// `STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR`.
    Dealt,
}

/// R1847000: a new map from `charted` (R5347010), edge last.
pub(crate) fn chart(rng: &mut Rng, charted: &[StarscapeReward]) -> Vec<StarscapeReward> {
    let mut nodes: Vec<StarscapeReward> = (1..STARSCAPE_EDGE_TRAVELS)
        .filter_map(|_| rng.pick(charted).copied())
        .collect();
    nodes.push(StarscapeReward::Edge);
    nodes
}

/// R8566017: the dealt map, edge last: every `STARSCAPE_DEALT_NODES` copy in a shuffled order, then a rare
/// roll per node for the Ancient Fleet.
pub(crate) fn deal(rng: &mut Rng) -> Vec<StarscapeReward> {
    let deck: Vec<StarscapeReward> = STARSCAPE_DEALT_NODES
        .iter()
        .flat_map(|&(reward, copies)| std::iter::repeat_n(reward, copies.max(0) as usize))
        .collect();
    let mut nodes: Vec<StarscapeReward> = rng
        .shuffle(&deck)
        .into_iter()
        .map(|reward| {
            if rng.rare(STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR) {
                StarscapeReward::AncientFleet
            } else {
                reward
            }
        })
        .collect();
    nodes.push(StarscapeReward::Edge);
    nodes
}

/// R1847000, R8566017: a new map as `how` charts it.
pub(crate) fn chart_with(rng: &mut Rng, how: StarscapeChart) -> Vec<StarscapeReward> {
    match how {
        StarscapeChart::Uniform(charted) => chart(rng, charted),
        StarscapeChart::Dealt => deal(rng),
    }
}

/// R1847000: a node's amount; none for the edge.
pub fn starscape_amount(reward: StarscapeReward) -> Option<i32> {
    STARSCAPE_REWARDS
        .iter()
        .find(|(listed, _)| *listed == reward)
        .map(|&(_, amount)| amount)
}

/// R1847001: a node is left (true before charting).
pub fn can_travel_starscape(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .starscape
        .as_ref()
        .is_none_or(|map| map.at < map.nodes.len() as i32)
}

/// R1847002: whether `player` has traveled their map this turn.
pub fn starscape_traveled_this_turn(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .starscape
        .as_ref()
        .is_some_and(|map| map.travelled_on == state.turn)
}

/// A travel ability while a node is left (R1847001), charting as `how` (R5347010, R8566017): Activate ♾️, or
/// with `shared` uses (R8566017) an Activate N whose every use spends one of `shared.1`'s too.
fn travel_ability(
    id: &str,
    label: &str,
    cost: Option<ActivationCost>,
    has: Option<HasHook>,
    edge_def_id: &'static str,
    how: StarscapeChart,
    shared: Option<(i32, &'static str)>,
) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: shared.map_or(ActivationUses::Unlimited, |(uses, _)| ActivationUses::Count(uses)),
        cost,
        targets: vec![],
        modes: vec![],
        can_activate: Some(condition_hook(|c: ConditionContext<'_>| {
            can_travel_starscape(c.state, c.controller)
        })),
        has,
        run: hook(move |_| {
            let mut effects = Vec::new();
            if let Some((_, sibling)) = shared {
                effects.push(spend_sibling_use(sibling));
            }
            effects.push(travel_starscape_with(edge_def_id, how));
            effects
        }),
    }
}

/// R8566017: the running card's `sibling` travel ability spends a use too, so the two share "Activate N".
fn spend_sibling_use(sibling: &'static str) -> Effect {
    Effect::new("spendSiblingTravel", move |ctx| {
        let Some(card) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
            return;
        };
        mark_ability_use(ctx.state, &card, sibling);
    })
}

/// R8566017: whether `card`'s travel abilities share their uses (an Activate N, each use spending both). Read
/// from the declarations themselves: their `has` hooks read this count, so `abilities_of` would recurse.
fn shares_travel_uses(state: &GameState, card: &crate::state::CardInstance) -> bool {
    crate::script::activation_decls(&crate::scripts::script_of(state, card))
        .iter()
        .any(|decl| {
            (decl.id == STARSCAPE_FREE_TRAVEL_ABILITY || decl.id == STARSCAPE_TRAVEL_ABILITY)
                && matches!(decl.uses, ActivationUses::Count(_))
        })
}

/// R4154203: travel-ability uses this turn by `player`'s field cards (R1751000), free or paid; travels that
/// share their uses (R8566017) count once.
pub fn starscape_activations_this_turn(state: &GameState, player: PlayerId) -> i32 {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::ItsLane)
        .into_iter()
        .map(|card| {
            let free = ability_uses_this_turn(state, card, STARSCAPE_FREE_TRAVEL_ABILITY);
            let paid = ability_uses_this_turn(state, card, STARSCAPE_TRAVEL_ABILITY);
            if shares_travel_uses(state, card) {
                free.max(paid)
            } else {
                free + paid
            }
        })
        .sum()
}

/// R1847002, R4154203: whether the next travel is free given `free` a turn: before the turn's first travel,
/// or while ability travels number 1 to `free`−1. A non-ability travel (Meditative+ #1.5 Star Chart) spends
/// the first free one if first, and no later one.
pub fn starscape_travel_free(state: &GameState, player: PlayerId, free: i32) -> bool {
    if free <= 0 {
        return false;
    }
    if !starscape_traveled_this_turn(state, player) {
        return true;
    }
    let made = starscape_activations_this_turn(state, player);
    made >= 1 && made < free
}

/// R1847002: the abilities through v0.6.6h: paid, plus a Radiant free first travel; Mana charted
/// (`STARSCAPE_CHART_BEFORE_5347`, R5347010).
pub fn starscape_abilities(radiant: bool, edge_def_id: &'static str) -> Vec<ActivationDecl> {
    starscape_abilities_charting(i32::from(radiant), edge_def_id, STARSCAPE_CHART_BEFORE_5347)
}

/// R1847002, R4154203: the paid travel, or a free one while `starscape_travel_free` holds; no Mana
/// (R5347010).
pub fn starscape_abilities_free(free: i32, edge_def_id: &'static str) -> Vec<ActivationDecl> {
    starscape_abilities_charting(free, edge_def_id, STARSCAPE_CHART)
}

/// R1847002, R4154203, R5347010: `starscape_abilities_free` charting from `charted`.
pub fn starscape_abilities_charting(
    free: i32,
    edge_def_id: &'static str,
    charted: &'static [StarscapeReward],
) -> Vec<ActivationDecl> {
    travel_abilities(free, edge_def_id, StarscapeChart::Uniform(charted), None)
}

/// R8566017: the travels on a dealt map, "Activate `uses`" a turn shared by the free and the paid travel
/// (a "Your Activates +N" aura adding to both, R8566009).
pub fn starscape_abilities_dealt(free: i32, uses: i32, edge_def_id: &'static str) -> Vec<ActivationDecl> {
    travel_abilities(free, edge_def_id, StarscapeChart::Dealt, Some(uses))
}

fn travel_abilities(
    free: i32,
    edge_def_id: &'static str,
    how: StarscapeChart,
    uses: Option<i32>,
) -> Vec<ActivationDecl> {
    let paid = Some(ActivationCost {
        mana: Some(STARSCAPE_TRAVEL_MANA),
        ..ActivationCost::default()
    });
    if free <= 0 {
        return vec![travel_ability(
            STARSCAPE_TRAVEL_ABILITY,
            "Travel one node",
            paid,
            None,
            edge_def_id,
            how,
            uses.map(|uses| (uses, STARSCAPE_FREE_TRAVEL_ABILITY)),
        )];
    }
    vec![
        travel_ability(
            STARSCAPE_FREE_TRAVEL_ABILITY,
            "Travel one node (free)",
            None,
            Some(read_hook(move |a| {
                starscape_travel_free(a.state, a.self_.controller, free)
            })),
            edge_def_id,
            how,
            uses.map(|uses| (uses, STARSCAPE_TRAVEL_ABILITY)),
        ),
        travel_ability(
            STARSCAPE_TRAVEL_ABILITY,
            "Travel one node",
            paid,
            Some(read_hook(move |a| {
                !starscape_travel_free(a.state, a.self_.controller, free)
            })),
            edge_def_id,
            how,
            uses.map(|uses| (uses, STARSCAPE_FREE_TRAVEL_ABILITY)),
        ),
    ]
}

/// R1847000: `player`'s map with amounts; absent before travel (D14).
pub fn starscape_view(state: &GameState, player: PlayerId) -> Option<StarscapeView> {
    let map = state.players[player].starscape.as_ref()?;
    Some(StarscapeView {
        nodes: map
            .nodes
            .iter()
            .map(|&reward| StarscapeNodeView {
                reward,
                amount: starscape_amount(reward),
            })
            .collect(),
        at: map.at,
    })
}
