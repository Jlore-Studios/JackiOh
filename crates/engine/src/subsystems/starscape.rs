//! Stinkyscape #148 Alteran Reach's starscape map (#1847, R1847000–R1847002), unreached until Stinkyscape
//! ships (R1420); `tests/rules/starscape.rs` proves it.
//!
//! Each player's public map (R1847000), `PlayerState.starscape`, is absent until their first travel (D14),
//! shared by their cards and kept after. Charted once from the match rng and stored, so replays see the same
//! map. A travel (R1847001) takes a node's reward; the edge gives the named card (a full hand burns it,
//! §2.4). First travels each turn may be free (R1847002; R4154203: one base, two Radiant), via two abilities
//! `has` switches between (R752).

use crate::config::{
    STARSCAPE_CHART, STARSCAPE_CHART_BEFORE_5347, STARSCAPE_EDGE_TRAVELS, STARSCAPE_REWARDS,
    STARSCAPE_TRAVEL_MANA,
};
use crate::effects::travel_starscape_charting;
use crate::rng::Rng;
use crate::script::{
    ActivationCost, ActivationDecl, ActivationUses, ConditionContext, HasHook, condition_hook, hook,
    read_hook,
};
use crate::state::GameState;
use crate::subsystems::activate::ability_uses_this_turn;
use crate::wire::{PlayerId, StarscapeNodeView, StarscapeReward, StarscapeView};

/// R1847002: the paid travel's id.
pub const STARSCAPE_TRAVEL_ABILITY: &str = "travel";
/// R1847002: the free travel's id.
pub const STARSCAPE_FREE_TRAVEL_ABILITY: &str = "free-travel";

/// R1847000: a new map from `charted` (R5347010), edge last.
pub(crate) fn chart(rng: &mut Rng, charted: &[StarscapeReward]) -> Vec<StarscapeReward> {
    let mut nodes: Vec<StarscapeReward> = (1..STARSCAPE_EDGE_TRAVELS)
        .filter_map(|_| rng.pick(charted).copied())
        .collect();
    nodes.push(StarscapeReward::Edge);
    nodes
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

/// A travel ability (Activate ♾️) while a node is left (R1847001), charting from `charted` (R5347010).
fn travel_ability(
    id: &str,
    label: &str,
    cost: Option<ActivationCost>,
    has: Option<HasHook>,
    edge_def_id: &'static str,
    charted: &'static [StarscapeReward],
) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Unlimited,
        cost,
        targets: vec![],
        modes: vec![],
        can_activate: Some(condition_hook(|c: ConditionContext<'_>| {
            can_travel_starscape(c.state, c.controller)
        })),
        has,
        run: hook(move |_| vec![travel_starscape_charting(edge_def_id, charted)]),
    }
}

/// R4154203: travel-ability uses this turn by `player`'s field cards (R1751000), free or paid.
pub fn starscape_activations_this_turn(state: &GameState, player: PlayerId) -> i32 {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::ItsLane)
        .into_iter()
        .map(|card| {
            ability_uses_this_turn(state, card, STARSCAPE_FREE_TRAVEL_ABILITY)
                + ability_uses_this_turn(state, card, STARSCAPE_TRAVEL_ABILITY)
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
            charted,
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
            charted,
        ),
        travel_ability(
            STARSCAPE_TRAVEL_ABILITY,
            "Travel one node",
            paid,
            Some(read_hook(move |a| {
                !starscape_travel_free(a.state, a.self_.controller, free)
            })),
            edge_def_id,
            charted,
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
