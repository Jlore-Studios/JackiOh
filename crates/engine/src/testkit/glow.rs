//! R195, R662: the yellow glow (`conditionActive`) in a viewer's own view (README §5): the key is `true` or
//! absent, read as JSON since presence is a wire question.

use serde::Serialize;
use serde_json::Value;

use crate::testkit::scenario::Scenario;
use crate::wire::PlayerId;

/// `card` as JSON, `None` for no card.
fn as_json<T: Serialize>(card: Option<&T>) -> Option<Value> {
    let value = serde_json::to_value(card?).expect("a view serializes");
    if value.is_null() { None } else { Some(value) }
}

/// Whether the key is present; present, it must be `true`.
pub fn glows<T: Serialize>(card: Option<&T>) -> bool {
    let Some(card) = as_json(card) else {
        panic!("no card at that place in the view");
    };
    let Some(active) = card.get("conditionActive") else {
        return false;
    };
    assert_eq!(
        active,
        &Value::Bool(true),
        "conditionActive is present and not true"
    );
    true
}

/// The viewer's own view as JSON.
fn view_json(s: &Scenario, viewer: PlayerId) -> Value {
    serde_json::to_value(s.view(viewer)).expect("a view serializes")
}

/// Does this hand card glow in its holder's view?
pub fn hand_glows(s: &Scenario, instance_id: &str, viewer: PlayerId) -> bool {
    let view = view_json(s, viewer);
    let Some(hand) = view["you"]["hand"].as_array() else {
        panic!("the viewer's own hand must travel in full (§10.8)");
    };
    glows(
        hand.iter()
            .find(|card| card.get("instanceId").and_then(Value::as_str) == Some(instance_id)),
    )
}

/// Does this backrow lane's (1-based) card glow in its controller's view?
pub fn backrow_glows(s: &Scenario, lane: usize, viewer: PlayerId) -> bool {
    let view = view_json(s, viewer);
    glows(
        view["you"]["backrow"]
            .as_array()
            .and_then(|row| row.get(lane.wrapping_sub(1))),
    )
}

/// The other seat's view of that lane: a face-down trap shows no glow.
pub fn opponent_sees_glow(s: &Scenario, lane: usize, owner: PlayerId) -> bool {
    let other = owner.opponent();
    let view = view_json(s, other);
    let zone = view["opponent"]["backrow"]
        .as_array()
        .and_then(|row| row.get(lane.wrapping_sub(1)))
        .filter(|zone| !zone.is_null());
    let Some(zone) = zone else {
        panic!("no card at that place in the view");
    };
    zone.get("conditionActive").is_some()
}
