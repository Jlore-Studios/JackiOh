//! SPEC §8.12 S+ #127 Corvus (R1420, R3535000, R101, R3554005, R767000, R5382005, R386).
//! Tribute 2 is the script's `tribute` (R101); `script_before_5382` replays Tribute 3 (R767000). R3554005: the
//! Activate takes any enemy tile and the line between this and it hits every Unit on it, friend or foe,
//! piercing Armor, drawn as a laser; Radiant Cleaves each neighbour not yet hit.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-127";

const TRIBUTE: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;
/// "Tribute 3", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 3;

/// One use a turn (R384).
const USES: i32 = 1;

const LASER: bool = true;

/// "Pierce": its hits ignore Armor (R3554005).
const PIERCE: bool = true;

/// R3554005: the line's rules now.
fn rules(ctx: &EffectContext<'_>) -> LineRules {
    LineRules {
        amount: param(ctx, "damage"),
        offers: None,
        cleave: ctx.radiant,
        laser: LASER,
        pierce: PIERCE,
    }
}

fn face(tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        activations: vec![ActivationDecl {
            id: "line".into(),
            label: "Choose an enemy tile: deal damage along the line".into(),
            uses: ActivationUses::Count(USES),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|ctx| line_damage_begin(rules(ctx))),
        }],
        resume: IndexMap::from([(LINE_STEP, hook(|ctx| line_damage_answered(rules(ctx), ctx)))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(TRIBUTE),
        radiant: face(TRIBUTE),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: face(TRIBUTE_BEFORE_9280),
        radiant: face(TRIBUTE_BEFORE_9280),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 3).
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: face(TRIBUTE_BEFORE_5382),
        radiant: face(TRIBUTE_BEFORE_5382),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::ai_policy::policy_actions;
    use crate::testing::*;

    /// R5382005: Tribute 2 since #5382 on both faces: refused a Unit short, paid by its fodder.
    #[test]
    fn r5382005_tribute_2_is_paid() {
        const FODDER: &str = "stand-in (0) 1/1";
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s127-tribute",
                json!({ "hand": [card_spec(ID, radiant)], "field": vec![FODDER; TRIBUTE as usize] }),
                json!({}),
            );
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE, "radiant {radiant}");
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1 })));
            let fodder: Vec<String> = (1..=TRIBUTE).map(|lane| s.unit_at(P1, lane).id).collect();
            s.play(ID, json!({ "zone": 1, "tributes": fodder }));
            for id in &fodder {
                s.expect_in_zone(id.as_str(), "graveyard");
            }
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "radiant {radiant}");
        }
    }

    const ARMORED: &str = "stand-in (0) 40/90 Armor 5";

    fn corvus_on(radiant: bool, lane: i32, p2: Value) -> Scenario {
        weapon_board(
            "s127",
            json!({ "field": [{ "def": ID, "radiant": radiant, "lane": lane }] }),
            p2,
        )
    }

    fn tile_offers(s: &Scenario) -> usize {
        legal_actions(s.state(), P1)
            .iter()
            .filter(|action| matches!(action, ActionBody::Answer { .. }))
            .count()
    }

    fn pick_tile(s: &mut Scenario, x: i32, y: i32) {
        let wanted = format!("{x},{y}");
        let state = s.state_mut();
        let pending = state.pending.as_mut().expect("a tile prompt");
        if !pending.options.iter().any(|option| option.key == wanted) {
            pending.options[0] = PromptOption {
                key: wanted.clone(),
                label: format!("Lane {}, forced", x + 1),
                selection: Selection::Mode {
                    option: wanted.clone(),
                },
                cost: None,
                radiant: None,
            };
        }
        s.answer(json!([wanted]));
    }

    #[test]
    fn r3554005_every_enemy_tile_is_offered_and_the_line_hits_with_pierce() {
        for radiant in [false, true] {
            let mut s = corvus_on(radiant, 1, json!({ "field": [{ "def": ARMORED, "lane": 3 }] }));
            s.activate(ID, json!({ "ability": "line" }));
            assert_eq!(tile_offers(&s), 10, "radiant {radiant}");
            pick_tile(&mut s, 2, 2);
            let armored = s.unit(P2, 3).map(|unit| unit.id).expect("the armored Unit");
            assert_eq!(
                s.stats(armored.as_str()).health,
                90 - 80,
                "radiant {radiant}: Pierce"
            );
            assert!(
                hits(s.last_events())
                    .iter()
                    .any(|(id, amount)| id == &armored && *amount == 80),
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn r3554005_radiant_cleaves() {
        let mut s = corvus_on(true, 1, json!({ "field": [VANILLA, VANILLA, VANILLA] }));
        // The ids are read before the line: its hits kill the 4/4 Units, which then leave the field.
        let first = s.unit_at(P2, 1).id;
        let second = s.unit_at(P2, 2).id;
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
        let dealt = hits(s.last_events());
        assert!(dealt.contains(&(first, 80)));
        assert!(dealt.contains(&(second, 80)), "the Cleave hit");
    }

    /// R3554005: only the Radiant face Cleaves; the base face's line hits the Unit on it and no neighbour.
    #[test]
    fn r3554005_the_base_face_does_not_cleave() {
        crate::register_all();
        let mut s = corvus_on(false, 1, json!({ "field": [VANILLA, VANILLA, VANILLA] }));
        let first = s.unit_at(P2, 1).id;
        let second = s.unit_at(P2, 2).id;
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
        assert_eq!(hits(s.last_events()), vec![(first, 80)], "the line's Unit alone");
        assert_eq!(s.card(&second).damage, 0, "its lane-2 neighbour is untouched");
    }

    #[test]
    fn r3554005_corvus_draws_a_laser() {
        for radiant in [false, true] {
            let mut s = corvus_on(radiant, 1, json!({ "field": [VANILLA] }));
            s.activate(ID, json!({ "ability": "line" }));
            pick_tile(&mut s, 0, 2);
            assert!(
                s.last_events().iter().any(|event| matches!(
                    event,
                    GameEvent::LineDrawn {
                        laser: Some(true),
                        ..
                    }
                )),
                "radiant {radiant}: a laser"
            );
        }
    }

    #[test]
    fn the_tile_prompt_is_answered_by_the_policy_and_the_timeout() {
        let mut s = corvus_on(false, 1, json!({ "field": [VANILLA] }));
        s.activate(ID, json!({ "ability": "line" }));
        assert!(
            policy_actions(s.state(), P1, Default::default())
                .iter()
                .any(|action| matches!(action, ActionBody::Answer { .. })),
            "the AI policy answers"
        );
        let timed_out = reduce(s.state(), &Action::new(ActionBody::Timeout, P1, "s127-t"));
        assert_eq!(timed_out.error, None);
        assert!(timed_out.state.pending.is_none());
    }

    #[test]
    fn once_a_turn_then_back() {
        let mut s = corvus_on(false, 1, json!({ "field": [VANILLA] }));
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "line" })));
        next_turn_of(&mut s, P1);
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
    }
}
