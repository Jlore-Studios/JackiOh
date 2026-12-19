//! SPEC §8.12 S+ #7 Blood Bonder (R1420, R3535000, R1, R5865030).
//! The Cry's two modes are declared at play (R81), in printed order, and chain every Unit of the
//! chosen side: `chain_units` spread for the enemy since issue #8389 (the hit dealt again, split among them
//! all, R8389007; shared before it), split for its controller's (R3554007). Both faces
//! choose (SP5); Armor is catalog data. Tribute 1 (§6.3) is the static flag `play_choices.rs`
//! validates, as #66 The Rock's: one of your Units, which the play's `tributes` names (R81, R90);
//! `script_v0_6_12c` keeps the free play before it and `script_before_balance_vg_i` the shared enemy chain
//! (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-007";

const ENEMY: &str = "enemy";
const FRIENDLY: &str = "friendly";

const TRIBUTE_COST: i32 = 1;

const SHARED: &str = "shared";
const SPREAD: &str = "spread";

fn blood_bonder(tribute: bool, enemy_kind: &'static str) -> Script {
    Script {
        static_flags: tribute.then(|| StaticFlags {
            tribute: Some(TRIBUTE_COST),
            ..StaticFlags::default()
        }),
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![ENEMY.to_string(), FRIENDLY.to_string()],
        }],
        cry: Some(hook(move |ctx| match ctx.modes.first().map(String::as_str) {
            Some(ENEMY) => vec![chain_units(json_as(json!({ "side": "enemy", "kind": enemy_kind })))],
            Some(FRIENDLY) => vec![chain_units(json_as(json!({ "side": "self", "kind": "split" })))],
            _ => Vec::new(),
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: blood_bonder(true, SPREAD),
        radiant: blood_bonder(true, SPREAD),
    }
}

pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: blood_bonder(true, SHARED),
        radiant: blood_bonder(true, SHARED),
    }
}

/// R767000: through v0.6.12c, no Tribute.
pub fn script_v0_6_12c() -> CardScripts {
    CardScripts {
        base: blood_bonder(false, SHARED),
        radiant: blood_bonder(false, SHARED),
    }
}

// S+ #7 Blood Bonder — SPEC §8.12 row 7 (R81, R3554007).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::ai_policy::policy_actions;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 2/30";
    const FODDER: &str = "stand-in (1) 1/1";
    const TRIBUTE_TEXT: &str = "ribute";

    fn hit(s: &mut Scenario, id: &str, amount: i32) {
        run_as(
            s,
            damage(json_as(json!({
                "to": { "of": "instance", "instanceId": id },
                "amount": amount,
            }))),
            P1,
        );
    }

    fn board(seed: &str, radiant: bool, p1: Value, p2: Value) -> Scenario {
        let mut p1 = p1;
        if p1.get("hand").is_none() {
            p1["hand"] = json!([{ "def": ID, "radiant": radiant }]);
        }
        weapon_board(seed, p1, p2)
    }

    #[test]
    fn r5865030_a_human_since_5865_so_speciesist_cannot_target_it_but_could_before() {
        const SPECIESIST: &str = "core-002"; // Speciesist: destroys an enemy non-Human Unit
        fn speciesist_on(s: &mut Scenario) -> &mut Scenario {
            let bonder = s.card(ID).id.clone();
            s.play(SPECIESIST, json!({ "targets": [{ "pick": "instance", "instanceId": bonder }] }))
        }
        crate::register_all();
        assert_eq!(crate::card_def(ID).name, "Blood Bonder");
        let board = || scenario(json!({ "p1": { "hand": [SPECIESIST] }, "p2": { "field": [ID] } }));
        let mut s = board();
        s.expect_refused(speciesist_on);
        s.expect_in_zone(ID, "field");
        let shipped = crate::shipped_catalog("v0.8.0").expect("v0.8.0 is carried");
        jackioh_engine::with_shipped(Some(shipped), || {
            assert_eq!(def_of(None, ID).name, "Churnwalker");
            let mut s = board();
            speciesist_on(&mut s);
            s.expect_in_zone(ID, "graveyard");
        });
    }

    #[test]
    fn r8389007_the_enemy_choice_deals_the_hit_again_split_among_every_chained_enemy() {
        for radiant in [false, true] {
            let mut s = board(
                "s007-enemy",
                radiant,
                json!({ "mana": 10, "field": [FODDER], "library": filler(4) }),
                json!({ "field": [TOUGH, TOUGH], "library": filler(4) }),
            );
            let fodder = s.unit_at(P1, 1).id;
            s.play(ID, json!({ "zone": 2, "modes": [ENEMY], "tributes": [fodder] }));
            let (first, second) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
            hit(&mut s, &first, 5);
            assert_eq!(s.card(&first).damage, 7);
            assert_eq!(s.card(&second).damage, 2, "the chained enemy takes its share");
        }
    }

    #[test]
    fn r8389007_the_enemy_chain_keeps_a_small_id_the_state_lists_as_spreading() {
        let mut s = board(
            "s007-enemy-id",
            false,
            json!({ "mana": 10, "field": [FODDER], "library": filler(4) }),
            json!({ "field": [TOUGH, TOUGH], "library": filler(4) }),
        );
        let fodder = s.unit_at(P1, 1).id;
        s.play(ID, json!({ "zone": 2, "modes": [ENEMY], "tributes": [fodder] }));
        let made = s.state().chains_made.expect("a chain made");
        assert_eq!(s.unit_at(P2, 1).shared_chain, Some(made));
        assert_eq!(s.unit_at(P2, 2).shared_chain, Some(made));
        assert_eq!(s.state().spread_chains, Some(vec![made]));
    }

    #[test]
    fn the_friendly_choice_splits_damage_rounded_down() {
        for radiant in [false, true] {
            let mut s = board(
                "s007-friendly",
                radiant,
                json!({ "mana": 10, "field": [TOUGH, TOUGH, FODDER], "library": filler(4) }),
                json!({ "library": filler(4) }),
            );
            let fodder = s.unit_at(P1, 3).id;
            s.play(ID, json!({ "zone": 4, "modes": [FRIENDLY], "tributes": [fodder] }));
            let tough = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
            let bonder = s.unit_at(P1, 4).id;
            hit(&mut s, &tough[0], 7);
            // 7 among the three chained friendlies is 2 each, rounded down: 2 — not 3 — on
            // the other Tough proves Blood Bonder shares the chain.
            for id in &tough {
                assert_eq!(s.card(id).damage, 2, "{id} took its share");
            }
            assert_eq!(s.card(&bonder).damage, 0, "its Armor absorbs its own share");
        }
    }

    #[test]
    fn the_enemy_choice_leaves_its_controllers_units_unchained() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = board(
                "s007-enemy-only",
                radiant,
                json!({ "mana": 10, "field": [TOUGH, TOUGH, FODDER], "library": filler(4) }),
                json!({ "field": [TOUGH, TOUGH], "library": filler(4) }),
            );
            let fodder = s.unit_at(P1, 3).id;
            s.play(ID, json!({ "zone": 4, "modes": [ENEMY], "tributes": [fodder] }));
            let own = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id, s.unit_at(P1, 4).id];
            for id in &own {
                assert_eq!(s.card(id).shared_chain, None, "radiant {radiant}: {id} is in no shared chain");
                assert_eq!(s.card(id).split_chain, None, "radiant {radiant}: {id} is in no split chain");
            }
            for lane in [1, 2] {
                assert!(
                    s.unit_at(P2, lane).shared_chain.is_some(),
                    "radiant {radiant}: the enemy is chained"
                );
            }
            hit(&mut s, &own[0], 5);
            assert_eq!(s.card(&own[0]).damage, 5);
            assert_eq!(s.card(&own[1]).damage, 0, "radiant {radiant}: the friendly Tough takes none of it");
            assert_eq!(s.unit_at(P2, 1).damage, 0, "radiant {radiant}: nor does the enemy");
        }
    }

    #[test]
    fn the_friendly_choice_leaves_the_enemy_units_unchained() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = board(
                "s007-friendly-only",
                radiant,
                json!({ "mana": 10, "field": [TOUGH, TOUGH, FODDER], "library": filler(4) }),
                json!({ "field": [TOUGH, TOUGH], "library": filler(4) }),
            );
            let fodder = s.unit_at(P1, 3).id;
            s.play(ID, json!({ "zone": 4, "modes": [FRIENDLY], "tributes": [fodder] }));
            let enemy = [s.unit_at(P2, 1).id, s.unit_at(P2, 2).id];
            for id in &enemy {
                assert_eq!(s.card(id).shared_chain, None, "radiant {radiant}: {id} is in no shared chain");
                assert_eq!(s.card(id).split_chain, None, "radiant {radiant}: {id} is in no split chain");
            }
            for lane in [1, 2, 4] {
                assert!(
                    s.unit_at(P1, lane).split_chain.is_some(),
                    "radiant {radiant}: the friendly is chained"
                );
            }
            hit(&mut s, &enemy[0], 5);
            assert_eq!(s.card(&enemy[0]).damage, 5, "radiant {radiant}: the whole hit stays on the enemy");
            assert_eq!(s.card(&enemy[1]).damage, 0, "radiant {radiant}: the other enemy takes none of it");
            for lane in [1, 2] {
                assert_eq!(s.unit_at(P1, lane).damage, 0, "radiant {radiant}: nor does a friendly");
            }
        }
    }

    #[test]
    fn both_faces_offer_both_choices_to_the_ai() {
        for radiant in [false, true] {
            let s = weapon_board(
                "s007-ai",
                json!({
                    "mana": 10,
                    "hand": [{ "def": ID, "radiant": radiant }],
                    "field": [FODDER],
                    "library": filler(4),
                }),
                json!({}),
            );
            let offered: Vec<Vec<String>> = legal_actions(s.state(), P1)
                .into_iter()
                .filter_map(|action| match action {
                    ActionBody::Play {
                        modes: Some(modes), ..
                    } => Some(modes),
                    _ => None,
                })
                .collect();
            assert!(
                offered.iter().any(|modes| modes == &[ENEMY]),
                "the enemy choice is offered"
            );
            assert!(
                offered.iter().any(|modes| modes == &[FRIENDLY]),
                "the friendly choice is offered"
            );
            assert!(
                !policy_actions(s.state(), P1, Default::default()).is_empty(),
                "the AI answers"
            );
        }
    }

    /// §6.3: a play that names no Tribute is refused, and the one it names dies.
    #[test]
    fn s6_3_tribute_1_a_play_must_name_a_unit_of_yours_which_dies() {
        for radiant in [false, true] {
            let mut s = board(
                "s007-tribute",
                radiant,
                json!({ "mana": 10, "field": [FODDER], "library": filler(4) }),
                json!({ "library": filler(4) }),
            );
            let fodder = s.unit_at(P1, 1).id;
            s.expect_refused_with(|s| s.play(ID, json!({ "zone": 2, "modes": [ENEMY] })), TRIBUTE_TEXT);
            s.play(ID, json!({ "zone": 2, "modes": [ENEMY], "tributes": [fodder.clone()] }));
            s.expect_in_zone(fodder.as_str(), "graveyard");
            assert_eq!(s.unit_at(P1, 2).def_id, ID);
        }
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_12c_plays_with_no_tribute() {
        crate::under_kept(ID, script_v0_6_12c(), || {
            let mut s = board(
                "s007-kept",
                false,
                json!({ "mana": 10, "field": [FODDER], "library": filler(4) }),
                json!({ "library": filler(4) }),
            );
            s.play(ID, json!({ "zone": 2, "modes": [ENEMY] }));
            assert_eq!(s.unit_at(P1, 2).def_id, ID);
            assert!(s.unit(P1, 1).is_some(), "no Tribute taken");
        });
    }
}
