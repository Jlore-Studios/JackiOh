//! SPEC §8.16 VG #4 Mobile Losers (R5865100, R7780000, R1, R411, R64, R688, R9663014, R767000).
//! The five into the open unit zones left to right (R7780000); Mid Mobile Loser's Cry fires (R1).
//! Support Mobile Loser is River Mobile Loser one time in ten (R9663014, `swaps`), which no text says.

use jackioh_engine::prelude::*;

use crate::query::RIVER;
use crate::river::summon_support_or_river;

pub const ID: &str = "vainglorious-004";

const FIVE: [&str; 5] = [
    "vainglorious-004-1", // Top Mobile Loser
    "vainglorious-004-2", // Jungle Mobile Loser
    "vainglorious-004-3", // Mid Mobile Loser
    "vainglorious-004-4", // Support Mobile Loser
    "vainglorious-004-5", // Bot Mobile Loser
];

const MID: &str = "vainglorious-004-3";
const SUPPORT: &str = "vainglorious-004-4";

/// R1: its Cry, if it was summoned into `lane`.
fn mid_cry(lane: i32) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(move |ctx: &mut EffectContext<'_>| {
            let unit = card_at(&*ctx.state, ZoneRef { player: ctx.controller, row: Row::Units, lane }).cloned();
            match unit {
                Some(unit) if identity_of(&unit.def_id) == MID && summoned_so_far(ctx).contains(&unit.id) => vec![unit.id],
                _ => Vec::new(),
            }
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

/// `swaps`: R9663014's River Mobile Loser; off for replays from before it.
pub(crate) fn losers(radiant: bool, swaps: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let lanes: Vec<i32> = open_zones(&*ctx.state, ctx.controller, Row::Units)
                .into_iter()
                .map(|slot| slot.lane)
                .collect();
            FIVE.iter()
                .zip(lanes)
                .flat_map(|(&def_id, lane)| {
                    if swaps && identity_of(def_id) == SUPPORT {
                        return vec![summon_support_or_river(def_id, RIVER.mobile_loser, lane, radiant)];
                    }
                    let summoned = summon(json_as(json!({ "defId": def_id, "lane": lane, "radiant": radiant })));
                    if identity_of(def_id) == MID {
                        vec![summoned, mid_cry(lane)]
                    } else {
                        vec![summoned]
                    }
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: losers(false, true),
        radiant: losers(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 4/4";
    const DECK: [&str; 4] = [FILLER, FILLER, FILLER, FILLER];

    fn cast(p1: Value, radiant_face: bool) -> Scenario {
        let mut side1 = merged(json!({ "library": DECK }), p1.clone());
        let mut hand = vec![json!({ "def": ID, "radiant": radiant_face }), json!(FILLER)];
        hand.extend(p1.get("hand").and_then(Value::as_array).cloned().unwrap_or_default());
        side1["hand"] = Value::Array(hand);
        let mut s = scenario(json!({ "p1": side1, "p2": { "hand": [FILLER], "library": DECK } }));
        s.play(ID, json!({}));
        s
    }

    fn row(s: &Scenario) -> Vec<Option<String>> {
        // R9663014: River Mobile Loser may stand for the fourth.
        let stood = |id: String| if id == RIVER.mobile_loser { FIVE[3].to_string() } else { id };
        (1..=UNIT_ZONES).map(|lane| s.unit(P1, lane).map(|unit| stood(unit.def_id))).collect()
    }

    fn some(ids: &[Option<&str>]) -> Vec<Option<String>> {
        ids.iter().map(|id| id.map(str::to_string)).collect()
    }

    #[test]
    fn r7780000_summons_the_five_left_to_right_on_its_face() {
        for radiant_face in [false, true] {
            let s = cast(json!({}), radiant_face);
            assert_eq!(row(&s), some(&FIVE.map(Some)));
            for lane in 1..=UNIT_ZONES {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.radiant), Some(radiant_face));
            }
        }
    }

    #[test]
    fn r7780000_a_full_zone_is_passed_over_and_the_last_loser_finds_none() {
        let s = cast(json!({ "field": [{ "def": BODY, "lane": 2 }] }), false);
        assert_eq!(
            row(&s),
            some(&[Some(FIVE[0]), Some(BODY), Some(FIVE[1]), Some(FIVE[2]), Some(FIVE[3])])
        );
        assert!(!s.events().iter().any(|e| matches!(e, GameEvent::Summoned { def_id, .. } if def_id == FIVE[4])));
    }

    #[test]
    fn r7780000_a_locked_zone_is_passed_over() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": DECK },
            "p2": { "hand": [FILLER], "library": DECK },
        }));
        lock_zone(s.state_mut(), ZoneRef { player: P1, row: Row::Units, lane: 1 });
        s.play(ID, json!({}));
        assert_eq!(row(&s), some(&[None, Some(FIVE[0]), Some(FIVE[1]), Some(FIVE[2]), Some(FIVE[3])]));
    }

    #[test]
    fn r1_mid_mobile_loser_s_cry_fires_right_after_its_summon() {
        let s = cast(json!({}), false);
        let order: Vec<String> = collect_events!(
            s.events(),
            GameEvent::Summoned { def_id, .. } => def_id.clone(),
            GameEvent::Rolled { .. } => "coin".to_string()
        );
        let mid = order.iter().position(|each| each == MID).expect("Mid Mobile Loser summoned");
        assert_eq!(order.get(mid + 1).map(String::as_str), Some("coin"));
        // Heads or tails, one of ICE or Glory joined the hand.
        let added: Vec<String> = s
            .hand(P1)
            .into_iter()
            .map(|card| card.def_id)
            .filter(|def| def == "vainglorious-098" || def == "vainglorious-099")
            .collect();
        assert_eq!(added.len(), 1);
    }

    #[test]
    fn r7780000_a_full_row_summons_nothing_and_fires_no_cry() {
        let field: Vec<Value> = (1..=UNIT_ZONES).map(|lane| json!({ "def": BODY, "lane": lane })).collect();
        let s = cast(json!({ "field": field }), false);
        assert!(!s.events().iter().any(|e| matches!(e, GameEvent::Summoned { .. })));
    }

    #[test]
    fn r9663014_support_mobile_loser_is_sometimes_river_mobile_loser_with_no_cry() {
        for radiant_face in [false, true] {
            const TRIES: usize = 200;
            let mut swapped = 0;
            for n in 0..TRIES {
                let mut s = scenario(json!({
                    "seed": format!("river-{n}"),
                    "p1": { "hand": [card_spec(ID, radiant_face), FILLER], "library": DECK },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                s.play(ID, json!({}));
                let support = s.unit_at(P1, 4);
                assert_eq!(support.radiant, radiant_face);
                assert_eq!(s.last_events_of("rolled").len(), 1, "Mid's coin alone");
                if support.def_id == RIVER.mobile_loser {
                    swapped += 1;
                } else {
                    assert_eq!(support.def_id, SUPPORT);
                }
            }
            // One in ten of 200: 20, give or take over three deviations.
            assert!((7..=33).contains(&swapped), "{swapped}");
        }
    }
}
