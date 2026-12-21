//! SPEC §8.11 TG #24 Goliath Situation (§5.1, §10.5, R33, R56, R61, R65, R70, R97, R99, R386, R396, R2199005,
//! R2476000, R8686000).
//! A Field Trap stays after firing (§5.1, R33), so each Unit the opponent plays fires it ("On reveal",
//! R2199005). C #10 Exile's trigger: §10.5's announce, the condition in `when` (R99, R61), "that Unit's cost"
//! the cost paid (R56, R70). Then `set_cost_override` on each hand card whose cost now (R65, R396: an X
//! card in hand costs 0) is under it (Radiant: at or under). A later discount adds to the override, never
//! below (0) (R65). The opponent never reads the new costs (R97). R8686000: its first firing remembers that
//! Unit's paid cost, which it shows after "that Unit" (R2476000), the dash before it has fired.

use jackioh_engine::effects::remember;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-024";

/// R8686000: the paid cost of the first Unit that fired it.
const FIRST: &str = "firstTrigger";
/// R2476000: the words its preview follows, on both faces.
const THAT_UNIT: &str = "that Unit";

/// The cost paid for a Unit the opponent plays, if it is one this face answers.
fn unit_played(ctx: &EffectContext<'_>, event: &GameEvent, radiant: bool) -> Option<i32> {
    let GameEvent::CardAnnounced { player, card_type, cost_paid, .. } = event else {
        return None;
    };
    if *player == ctx.controller || *card_type != CardType::Unit {
        return None;
    }
    if radiant && *cost_paid < param(ctx, "minCost") {
        return None;
    }
    Some(*cost_paid)
}

fn goliath(radiant: bool) -> Script {
    let trigger = TriggerDef::new("goliath-situation", &[GameEventType::CardAnnounced], move |ctx, event| {
        let Some(cost) = unit_played(ctx, event, radiant) else {
            return vec![];
        };
        let set_cost = param(&*ctx, "setCost");
        let first = recalled(ctx, FIRST).is_none().then(|| remember(json_as(json!({ "key": FIRST, "value": cost }))));
        zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand)
            .into_iter()
            .filter(|card| {
                let now = cost_now(ctx.state, card);
                if radiant { now <= cost } else { now < cost }
            })
            .map(|card| {
                set_cost_override(json_as(json!({
                    "target": { "of": "instance", "instanceId": card.id },
                    "cost": set_cost,
                    "inHandOnly": true,
                })))
            })
            .chain(first)
            .collect()
    })
    .with_when(move |ctx, event| unit_played(ctx, event, radiant).is_some());
    Script {
        triggers: vec![trigger],
        preview: Some(preview()),
        ..Script::default()
    }
}

/// R8686000, R2476000: the first firing's cost after "that Unit", the dash before it has fired; asked where
/// its viewer may read the card (face-up, or its controller's own face-down one), and each firing was a
/// public play at a public price (R56).
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let first = ctx.self_.memory.get(FIRST).and_then(Value::as_i64).and_then(|cost| i32::try_from(cost).ok());
        vec![PreviewValue {
            label: THAT_UNIT.to_string(),
            value: first.unwrap_or(0),
            display: Some(first.map_or_else(|| NOTHING_REMEMBERED.to_string(), |cost| cost.to_string())),
            ids: None,
        }]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: goliath(false),
        radiant: goliath(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const GOLIATH: &str = super::ID;
    // p1's hand, (1) to (5).
    const ONE: &str = "core-008";
    const TWO: &str = "stand-in (2) 4/1 R8/2";
    const THREE: &str = "core-053";
    const FOUR: &str = "core-043";
    
    // p2's plays.
    const VANILLA: &str = "core-008";
    const TWO_UNIT: &str = "stand-in (2) 4/1 R8/2";
    const BIG_FELINOR: &str = "core-043";
    const TOKEN_MAKER: &str = "core-015"; // Me and Mr Token: Cry: summon a Rush Token
    const HIT_JOB: &str = "core-016"; // Hit Job: rides along so the turn does not auto-end (R82)

    fn setup(radiant: bool, p2_hand: Value) -> Scenario {
        crate::register_all();
        let mut hand = p2_hand.as_array().cloned().unwrap_or_default();
        hand.push(json!(HIT_JOB));
        scenario(json!({
            "seed": "goliath",
            "active": "p2",
            "p1": {
                "hand": [ONE, TWO, THREE, FOUR, { "def": ONE, "costOverride": 5 }],
                "backrow": [{ "def": GOLIATH, "radiant": radiant, "faceUp": false, "lane": 1 }],
            },
            "p2": { "hand": hand, "mana": 20 },
        }))
    }

    /// p1's hand costs, in hand order.
    fn costs(s: &Scenario) -> Vec<i32> {
        s.hand(P1).iter().map(|card| cost_now(s.state(), card)).collect()
    }

    #[test]
    fn r33_it_is_set_face_down() {
        let s = setup(false, json!([]));
        assert_eq!(s.backrow(P1, 1).unwrap().face_up, Some(false));
        assert_eq!(costs(&s), vec![1, 2, 3, 4, 5]);
    }

    fn trap_id(s: &Scenario) -> String {
        s.backrow(P1, 1).expect("Goliath Situation is set").id.clone()
    }

    fn shown(cost: i32, display: &str) -> Vec<(String, i32, Option<String>)> {
        vec![("that Unit".to_string(), cost, Some(display.to_string()))]
    }

    #[test]
    fn r8686000_face_down_and_unfired_its_controller_reads_the_dash_and_the_opponent_nothing() {
        let s = setup(false, json!([]));
        let trap = trap_id(&s);
        assert_eq!(crate::preview_seen(&s, P1, &trap), shown(0, "—"));
        assert_eq!(crate::preview_seen(&s, P2, &trap), vec![]);
    }

    #[test]
    fn r8686000_it_remembers_the_first_units_paid_cost_and_a_later_firing_leaves_it() {
        let mut s = setup(false, json!([TWO_UNIT, BIG_FELINOR]));
        let trap = trap_id(&s);
        s.play(TWO_UNIT, json!({ "zone": 1 }));
        assert_eq!(crate::preview_seen(&s, P1, &trap), shown(2, "2"));
        assert_eq!(crate::preview_seen(&s, P2, &trap), shown(2, "2"));

        // The (4) fires it again and sets the (2) and (3) to (0), but the first firing stays remembered.
        s.play(BIG_FELINOR, json!({ "zone": 2 }));
        assert_eq!(s.count(GameEventType::TrapFired), 2);
        assert_eq!(costs(&s), vec![0, 0, 0, 4, 5]);
        assert_eq!(crate::preview_seen(&s, P2, &trap), shown(2, "2"));
    }

    mod base {
        use super::*;

        #[test]
        fn r2199005_an_opponents_4_unit_reveals_it_and_it_stays_face_up() {
            let mut s = setup(false, json!([BIG_FELINOR]));
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            assert_eq!(s.count(GameEventType::TrapFired), 1);
            let trap = s.backrow(P1, 1).expect("a Field Trap stays");
            assert_eq!(trap.def_id, GOLIATH);
            assert_ne!(trap.face_up, Some(false));
        }

        #[test]
        fn r56_your_1_2_and_3_cards_cost_0_your_4_and_5_do_not() {
            let mut s = setup(false, json!([BIG_FELINOR]));
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            assert_eq!(costs(&s), vec![0, 0, 0, 4, 5]);
        }

        #[test]
        fn r2199005_a_later_dearer_unit_fires_it_again() {
            let mut s = scenario(json!({
                "seed": "goliath",
                "active": "p2",
                "p1": {
                    "hand": [ONE, FOUR, { "def": TWO, "costOverride": 5 }, { "def": THREE, "costOverride": 5 }],
                    "backrow": [{ "def": GOLIATH, "faceUp": false, "lane": 1 }],
                },
                "p2": { "hand": [TWO_UNIT, { "def": BIG_FELINOR, "costMod": 1 }, HIT_JOB], "mana": 20 },
            }));
            s.play(TWO_UNIT, json!({ "zone": 1 }));
            assert_eq!(costs(&s), vec![0, 4, 5, 5]);

            // A (5) Unit fires it a second time: the (4) costs (0) now, the (5)s do not.
            s.play(BIG_FELINOR, json!({ "zone": 2 }));
            assert_eq!(s.count(GameEventType::TrapFired), 2);
            assert_eq!(costs(&s), vec![0, 0, 5, 5]);
        }

        #[test]
        fn r61_a_spell_or_a_summon_fires_nothing() {
            let mut s = setup(false, json!([TRUE_STRIKE, TOKEN_MAKER]));
            s.play(TRUE_STRIKE, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
            assert_eq!(s.count(GameEventType::TrapFired), 0);

            // The (1) Unit is played and fires it; the Rush Token its Cry summons is no play.
            s.play(TOKEN_MAKER, json!({ "zone": 1 }));
            assert_eq!(s.count(GameEventType::TrapFired), 1);
        }

        #[test]
        fn r61_its_controllers_own_unit_fires_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [BIG_FELINOR, ONE, TWO, HIT_JOB], "mana": 20,
                    "backrow": [{ "def": GOLIATH, "faceUp": false, "lane": 1 }],
                },
            }));
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            assert_eq!(s.count(GameEventType::TrapFired), 0);
            assert_eq!(s.backrow(P1, 1).unwrap().face_up, Some(false));
        }

        #[test]
        fn r56_a_discounted_unit_is_read_at_the_price_paid() {
            let mut s = scenario(json!({
                "seed": "goliath",
                "active": "p2",
                "p1": {
                    "hand": [ONE, TWO, THREE, FOUR],
                    "backrow": [{ "def": GOLIATH, "faceUp": false, "lane": 1 }],
                },
                "p2": { "hand": [{ "def": BIG_FELINOR, "costMod": -2 }, HIT_JOB], "mana": 20 },
            }));
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            // Paid (2): only the (1) is under it.
            assert_eq!(costs(&s), vec![0, 2, 3, 4]);
        }

        #[test]
        fn r97_the_opponent_never_reads_the_new_costs() {
            let mut s = setup(false, json!([BIG_FELINOR]));
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            let seen = s.view(P2);
            let changes: Vec<&GameEvent> =
                seen.events.iter().filter(|e| matches!(e, GameEvent::CostChanged { .. })).collect();
            assert!(!changes.is_empty());
            for change in changes {
                let json = serde_json::to_value(change).unwrap();
                assert_eq!(json["cost"], json!(HIDDEN_COST), "{json}");
            }
        }

        #[test]
        fn r386_set_cost_reads_through_param() {
            let mut s = setup(false, json!([BIG_FELINOR]));
            assert_eq!(degrade_number(&mut s, GOLIATH, "setCost"), 1);
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            assert_eq!(costs(&s), vec![1, 1, 1, 4, 5]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2199005_a_1_unit_leaves_it_set_a_2_unit_fires_it() {
            let mut s = setup(true, json!([VANILLA, TWO_UNIT]));
            s.play(VANILLA, json!({ "zone": 1 }));
            assert_eq!(s.count(GameEventType::TrapFired), 0);
            assert_eq!(s.backrow(P1, 1).unwrap().face_up, Some(false));

            s.play(TWO_UNIT, json!({ "zone": 2 }));
            assert_eq!(s.count(GameEventType::TrapFired), 1);
        }

        #[test]
        fn r8686000_a_unit_too_cheap_to_fire_it_is_not_remembered_the_first_that_fires_it_is() {
            let mut s = setup(true, json!([VANILLA, TWO_UNIT]));
            let trap = trap_id(&s);
            s.play(VANILLA, json!({ "zone": 1 }));
            assert_eq!(crate::preview_seen(&s, P1, &trap), shown(0, "—"));

            s.play(TWO_UNIT, json!({ "zone": 2 }));
            assert_eq!(crate::preview_seen(&s, P2, &trap), shown(2, "2"));
        }

        #[test]
        fn r2199005_cards_costing_exactly_the_paid_cost_become_0_too() {
            let mut s = setup(true, json!([BIG_FELINOR]));
            s.play(BIG_FELINOR, json!({ "zone": 1 }));

            assert_eq!(costs(&s), vec![0, 0, 0, 0, 5]);
        }

        #[test]
        fn r386_min_cost_reads_through_param() {
            let mut s = setup(true, json!([VANILLA]));
            assert_eq!(upgrade_number(&mut s, GOLIATH, "minCost"), 1);
            s.play(VANILLA, json!({ "zone": 1 }));

            assert_eq!(s.count(GameEventType::TrapFired), 1);
            assert_eq!(costs(&s), vec![0, 2, 3, 4, 5]);
        }
    }
}
