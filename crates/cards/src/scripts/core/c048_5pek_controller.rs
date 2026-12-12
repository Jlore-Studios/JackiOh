//! #48 5pek Controller (SPEC §8.2; §8 Conventions: the radiant cell replaces the base, "all units" is
//! one of its options; R5382015, R1838000, R767000, R20, R4453000). R81: the radiant choice is a DECLARED mode in the play action (`chosen_options`).
//! Switches positions (§4.1, §4.6, R91; top of Stack only, R13).

use jackioh_engine::effects::{chosen_options, switch_all_positions};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-048";

/// §8.2's two radiant options, as the play action spells them (R81).
const ENEMY: &str = "enemy";
const ALL: &str = "all";

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| vec![switch_all_positions(json_as(json!({ "side": "both" })))])),
            ..Script::default()
        },
        radiant: Script {
            modes: vec![ModeDecl {
                kind: PromptKind::Mode,
                options: vec![ENEMY.to_string(), ALL.to_string()],
            }],
            cry: Some(hook(|ctx| {
                // R81/R90: the mode arrived with the play; none carried means unnarrowed, and "all units" is
                // what the card does then.
                let mode = chosen_options(ctx).into_iter().next();
                let side = if mode.as_deref() == Some(ENEMY) { "enemy" } else { "both" };
                vec![switch_all_positions(json_as(json!({ "side": side })))]
            })),
            ..Script::default()
        },
    }
}

// #48 5pek Controller (R20, R81). R20: no `exertion.switched` moved and an attacked unit still flips
// (§4.1); R81: the declared mode opens no `PendingChoice`.
#[cfg(test)]
mod tests {
    use super::{ID, script};
    use crate::testing::*;

    fn def() -> CardDef {
        crate::register_all();
        crate::card_def(ID)
    }

    const CONTROLLER: &str = "core-048";
    /// The radiant face in hand, so the modal text is the one that resolves (§5.2).
    fn radiant_controller() -> Value {
        json!({ "def": CONTROLLER, "radiant": true })
    }
    const SEVEN_SEVEN: &str = "core-025";
    const POINTMASTER: &str = "core-020";
    const DUELIST: &str = "core-045";
    const TIMMY: &str = "core-011";
    const SPIKEY: &str = "core-065-1";

    fn position_at(g: &Scenario, player: PlayerId, lane: i32) -> Option<Position> {
        g.unit(player, lane).and_then(|unit| unit.position)
    }

    fn exertion_at(g: &Scenario, player: PlayerId, lane: i32) -> Option<Exertion> {
        g.unit(player, lane).map(|unit| unit.exertion)
    }

    mod c5pek_controller {
        use super::*;

        #[test]
        fn base_every_unit_on_both_sides_switches_position_in_either_direction() {
            let mut g = scenario(json!({
                "p1": {
                    "hand": [CONTROLLER],
                    "field": [
                        { "def": SEVEN_SEVEN, "lane": 1 },
                        { "def": POINTMASTER, "lane": 2, "position": "DEF" },
                    ],
                },
                "p2": {
                    "field": [
                        { "def": DUELIST, "lane": 1 },
                        { "def": TIMMY, "lane": 2, "position": "DEF" },
                    ],
                },
            }));
            assert_eq!(position_at(&g, PlayerId::P1, 1), Some(Position::Atk));
            assert_eq!(position_at(&g, PlayerId::P1, 2), Some(Position::Def));

            g.play(CONTROLLER, json!({}));

            assert_eq!(position_at(&g, PlayerId::P1, 1), Some(Position::Def));
            assert_eq!(position_at(&g, PlayerId::P1, 2), Some(Position::Atk));
            assert_eq!(position_at(&g, PlayerId::P2, 1), Some(Position::Def));
            assert_eq!(position_at(&g, PlayerId::P2, 2), Some(Position::Atk));
            g.expect_events(json!(["cardPlayed", "positionSwitched"]));
            g.expect_mana(PlayerId::P1, 4);
        }

        /// "R4453000: a Spell's every-Unit switch passes a Unit Immune to Spells by (§6.1)"
        #[test]
        fn r4453000_an_immune_unit_keeps_its_position() {
            let mut g = scenario(json!({
                "p1": {
                    "hand": [CONTROLLER],
                    "field": [
                        { "def": SEVEN_SEVEN, "lane": 1 },
                        { "def": POINTMASTER, "lane": 2, "position": "DEF" },
                    ],
                },
                "p2": {
                    "field": [
                        { "def": DUELIST, "lane": 1 },
                        { "def": TIMMY, "lane": 2, "position": "DEF" },
                    ],
                },
            }));
            let warded = g.unit(PlayerId::P2, 2).map(|unit| unit.id).expect("p2's lane 2");
            g.card_mut(warded.as_str()).granted_keywords.push(Keyword::ImmuneToSpells);

            g.play(CONTROLLER, json!({}));

            assert_eq!(position_at(&g, PlayerId::P2, 2), Some(Position::Def), "the immune Unit stays");
            assert_eq!(position_at(&g, PlayerId::P1, 1), Some(Position::Def));
            assert_eq!(position_at(&g, PlayerId::P1, 2), Some(Position::Atk));
            assert_eq!(position_at(&g, PlayerId::P2, 1), Some(Position::Def));
        }

        #[test]
        fn r20_base_the_switch_spends_no_exertion_nothings_switched_flag_moves() {
            let mut g = scenario(json!({
                "p1": { "hand": [CONTROLLER], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": DUELIST, "lane": 1 }, { "def": TIMMY, "lane": 2, "position": "DEF" }] },
            }));

            g.play(CONTROLLER, json!({}));

            for (player, lane) in [(PlayerId::P1, 1), (PlayerId::P2, 1), (PlayerId::P2, 2)] {
                let exertion = exertion_at(&g, player, lane);
                assert_eq!(
                    exertion.as_ref().map(|e| e.switched),
                    Some(false),
                    "{player} lane {lane} spent a switch",
                );
                assert_eq!(exertion.as_ref().map(|e| e.attacked), Some(false));
            }
        }

        #[test]
        fn r20_base_a_unit_that_already_attacked_this_turn_still_switches() {
            let mut g = scenario(json!({
                "p1": { "hand": [CONTROLLER], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "library": [TIMMY] },
            }));
            let Some(attacker) = g.unit(PlayerId::P1, 1).map(|unit| unit.id) else {
                panic!("setup: p1 should hold the 7/7");
            };

            g.attack(&attacker, "hero");
            g.expect_health(PlayerId::P2, 23);
            assert!(g.card(&attacker).exertion.attacked);

            g.play(CONTROLLER, json!({}));

            assert_eq!(g.card(&attacker).position, Some(Position::Def));
            assert!(!g.card(&attacker).exertion.switched);
        }

        #[test]
        fn s4_1_base_spikey_pillow_stays_in_attack_while_everything_around_it_flips() {
            let mut g = scenario(json!({
                "p1": {
                    "hand": [CONTROLLER],
                    "field": [{ "def": SPIKEY, "lane": 1 }, { "def": SEVEN_SEVEN, "lane": 2 }],
                },
                "p2": { "field": [{ "def": DUELIST, "lane": 1 }] },
            }));

            g.play(CONTROLLER, json!({}));

            // `StaticFlags.neverDefense` makes `switchPosition` refuse it; the rest still switch.
            assert_eq!(position_at(&g, PlayerId::P1, 1), Some(Position::Atk));
            assert_eq!(exertion_at(&g, PlayerId::P1, 1).map(|e| e.switched), Some(false));
            assert_eq!(position_at(&g, PlayerId::P1, 2), Some(Position::Def));
            assert_eq!(position_at(&g, PlayerId::P2, 1), Some(Position::Def));
        }

        #[test]
        fn r81_radiant_mode_enemy_only_the_opponents_units_switch_no_prompt() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_controller()], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": DUELIST, "lane": 1 }, { "def": TIMMY, "lane": 2, "position": "DEF" }] },
            }));

            g.play(CONTROLLER, json!({ "modes": ["enemy"] }));

            assert_eq!(position_at(&g, PlayerId::P1, 1), Some(Position::Atk));
            assert_eq!(position_at(&g, PlayerId::P2, 1), Some(Position::Def));
            assert_eq!(position_at(&g, PlayerId::P2, 2), Some(Position::Atk));
            // R81: a declared mode travels with the play, so resolution never paused.
            assert!(g.state().pending.is_none());
            assert!(!g.events().iter().any(|event| event.event_type() == GameEventType::PromptOpened));
        }

        #[test]
        fn radiant_mode_all_both_sides_switch_exactly_as_the_base_face_does() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_controller()], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": DUELIST, "lane": 1 }] },
            }));

            g.play(CONTROLLER, json!({ "modes": ["all"] }));

            assert_eq!(position_at(&g, PlayerId::P1, 1), Some(Position::Def));
            assert_eq!(position_at(&g, PlayerId::P2, 1), Some(Position::Def));
            assert_eq!(exertion_at(&g, PlayerId::P1, 1).map(|e| e.switched), Some(false));
        }

        #[test]
        fn r20_radiant_the_enemy_only_switch_spends_no_enemy_exertion_either() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_controller()], "field": [{ "def": SEVEN_SEVEN, "lane": 1 }] },
                "p2": { "field": [{ "def": DUELIST, "lane": 1 }] },
            }));

            g.play(CONTROLLER, json!({ "modes": ["enemy"] }));

            assert_eq!(exertion_at(&g, PlayerId::P2, 1).map(|e| e.switched), Some(false));
        }

        #[test]
        fn r81_only_the_radiant_face_declares_a_mode_and_it_declares_no_targets() {
            let def = def();
            assert_eq!(def.id, CONTROLLER);
            assert_eq!(serde_json::to_value(def.type_).unwrap(), json!("Spell"));
            assert_eq!(serde_json::to_value(def.cost).unwrap(), json!(0));
            let scripts = script();
            assert!(scripts.base.modes.is_empty());
            assert_eq!(
                serde_json::to_value(&scripts.radiant.modes).unwrap(),
                json!([{ "kind": "mode", "options": ["enemy", "all"] }]),
            );
            assert!(scripts.base.targets.is_empty());
            assert!(scripts.radiant.targets.is_empty());
        }
    }
}
