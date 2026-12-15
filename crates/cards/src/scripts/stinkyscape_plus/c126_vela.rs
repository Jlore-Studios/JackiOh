//! SPEC §8.12 S+ #126 Vela (R1420, R3535000, R101, R3554005, R767000, R5382005, R386, R5718000).
//! Tribute 1 is the script's `tribute` (R101); `script_before_5382` replays Tribute 2 (R767000). R3554005: the
//! Activate takes any enemy tile and the line between this and it hits every Unit on it, friend or foe,
//! piercing Armor; Radiant Cleaves each neighbour not yet hit.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-126";

const TRIBUTE: i32 = 1;
/// "Tribute 2", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 2;

/// One use a turn (R384).
const USES: i32 = 1;

const LASER: bool = false;

/// "Pierce": its hits ignore Armor (R3554005).
const PIERCE: bool = true;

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

/// R767000: the scripts through v0.7.0 (Tribute 2).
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

    /// R5382005: Tribute 1 since #5382 on both faces: refused a Unit short, paid by its fodder.
    #[test]
    fn r5382005_tribute_1_is_paid() {
        const FODDER: &str = "stand-in (0) 1/1";
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s126-tribute",
                json!({ "hand": [{ "def": ID, "radiant": radiant }], "field": vec![FODDER; TRIBUTE as usize] }),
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

    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";

    fn vela_on(radiant: bool, lane: i32, p2: Value) -> Scenario {
        weapon_board(
            "s126",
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
    fn r5718000_each_enemy_tile_names_its_zone_so_it_is_picked_on_the_board() {
        let mut s = vela_on(false, 1, json!({}));
        s.activate(ID, json!({ "ability": "line" }));
        let Some(PendingView::ForYou(pending)) = s.view(P1).pending else {
            panic!("the tile prompt is open for its user");
        };
        assert_eq!(pending.options.len(), 10);
        for option in &pending.options {
            let (x, y) = option.key["mode:".len()..].split_once(',').expect("an x,y tile");
            let row = if y == "2" { Row::Units } else { Row::Backrow };
            let lane = x.parse::<i32>().expect("a column") + 1;
            assert_eq!(option.at, Some(BoardPlace::zone(P2, row, lane)), "{}", option.key);
        }
    }

    #[test]
    fn r3554005_every_enemy_tile_is_offered_and_the_line_hits_with_pierce() {
        for radiant in [false, true] {
            let mut s = vela_on(radiant, 1, json!({ "field": [{ "def": ARMORED, "lane": 3 }] }));
            s.activate(ID, json!({ "ability": "line" }));
            assert_eq!(tile_offers(&s), 10, "radiant {radiant}");
            // Straight ahead at the enemy Units at lane 3: Pierce goes through Armor.
            pick_tile(&mut s, 2, 2);
            let hits = hits(s.last_events());
            assert!(!hits.is_empty(), "radiant {radiant}");
            let armored = s.unit(P2, 3).map(|unit| unit.id).expect("the armored Unit");
            assert_eq!(s.stats(armored.as_str()).health, 60 - 8, "radiant {radiant}");
            assert!(
                hits.iter().any(|(id, amount)| id == &armored && *amount == 8),
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn r3554005_radiant_cleaves() {
        let mut s = vela_on(true, 1, json!({ "field": [VANILLA, VANILLA, VANILLA] }));
        // Ids are read before the line: its hits kill the 4/4 Units.
        let first = s.unit_at(P2, 1).id;
        let second = s.unit_at(P2, 2).id;
        s.activate(ID, json!({ "ability": "line" }));
        // At the enemy Units at lane 1: the line hits it, the Cleave its lane-2 neighbour once.
        pick_tile(&mut s, 0, 2);
        let dealt: Vec<(String, i32)> = hits(s.last_events());
        assert!(dealt.contains(&(first.clone(), 8)));
        assert!(dealt.contains(&(second.clone(), 8)), "the Cleave hit");
    }

    /// R3554005: only the Radiant face Cleaves; the base face's line hits the Unit on it and no neighbour.
    #[test]
    fn r3554005_the_base_face_does_not_cleave() {
        crate::register_all();
        let mut s = vela_on(false, 1, json!({ "field": [VANILLA, VANILLA, VANILLA] }));
        let first = s.unit_at(P2, 1).id;
        let second = s.unit_at(P2, 2).id;
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
        assert_eq!(hits(s.last_events()), vec![(first, 8)], "the line's Unit alone");
        assert_eq!(s.card(&second).damage, 0, "its lane-2 neighbour is untouched");
    }

    #[test]
    fn the_tile_prompt_is_answered_by_the_policy_and_the_timeout() {
        let mut s = vela_on(false, 1, json!({ "field": [VANILLA] }));
        s.activate(ID, json!({ "ability": "line" }));
        assert!(
            policy_actions(s.state(), P1, Default::default())
                .iter()
                .any(|action| matches!(action, ActionBody::Answer { .. })),
            "the AI policy answers"
        );
        let timed_out = reduce(s.state(), &Action::new(ActionBody::Timeout, P1, "s126-t"));
        assert_eq!(timed_out.error, None);
        assert!(timed_out.state.pending.is_none());
    }

    #[test]
    fn once_a_turn_then_back() {
        let mut s = vela_on(false, 1, json!({ "field": [VANILLA] }));
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "line" })));
        next_turn_of(&mut s, P1);
        s.activate(ID, json!({ "ability": "line" }));
        pick_tile(&mut s, 0, 2);
    }
}
