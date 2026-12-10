//! One-pick `Selection[]` builders for a play's `targets` or a prompt's `answer`, and `instance_ids`. Not
//! globbed in; acceptance.rs refuses a test's own copy (#1826, #3827).

use std::fmt::Display;

use serde_json::{Value, json};

use crate::state::CardInstance;
use crate::testkit::scenario::{CardRef, Scenario, SeatRef};
use crate::wire::Selection;

/// The pick of instance `instance_id`.
pub fn id(instance_id: &str) -> Value {
    json!([{ "pick": "instance", "instanceId": instance_id }])
}

/// The pick of `card`.
pub fn instance(card: &CardInstance) -> Value {
    id(&card.id)
}

/// The pick of the card `card` names in `s`.
pub fn card(s: &Scenario, card: impl Into<CardRef>) -> Value {
    instance(s.card(card))
}

/// The pick of `player`'s unit in lane `lane`.
pub fn unit_at(s: &Scenario, player: impl SeatRef, lane: i32) -> Value {
    instance(&s.unit_at(player, lane))
}

/// The pick of prompt option `option`.
pub fn mode(option: impl AsRef<str>) -> Value {
    json!([{ "pick": "mode", "option": option.as_ref() }])
}

/// The pick of `player`'s hero.
pub fn hero(player: impl Display) -> Value {
    json!([{ "pick": "hero", "player": player.to_string() }])
}

/// A play's `targets` around `picks`.
pub fn targets(picks: Value) -> Value {
    json!({ "targets": picks })
}

/// The instance picks' ids in `selections`, in order.
pub fn instance_ids(selections: &[Selection]) -> Vec<String> {
    selections
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .collect()
}
