//! SPEC §8.16 VG #81.3 Mimicked Shadowreaper (R5865100, R1, R59, R46, R384, R346, R3548003, R119, R5865961).
//! Also R767000 and R9131000 (Immutable by its script, not its text).
//! A Field Spell token of #81. Cry: destroys every Unit with 5 or more Attack (Radiant: the enemy's), all
//! marked together. Activate, once a turn: 2 damage (Radiant 3, with Pierce) to any character. After each card
//! its controller plays and resolves (not the play that put it there, nor a cast on draw), it refreshes.
//! Since #8566 its Cry also gives your hero `armor` Armor (3, Radiant 6; `with_hero_armor`, R8566003).

use jackioh_engine::prelude::*;

use super::c081_the_mimicked_otherworld::with_hero_armor;
use jackioh_engine::subsystems::activate::ACTIVATIONS_MEMORY_KEY;

pub const ID: &str = "vainglorious-081-3";

const REAP_ATTACK: i32 = 5;

const ABILITY: &str = "reap";

fn reap(enemy_only: bool) -> Hook {
    hook(move |ctx| {
        let controller = ctx.controller;
        let reap_attack = param_or(&*ctx, "minAttack", REAP_ATTACK);
        let sides = if enemy_only {
            vec![opponent_of(controller)]
        } else {
            vec![controller, opponent_of(controller)]
        };
        let mut doomed: Vec<String> = Vec::new();
        for side in sides {
            for unit in active_units_of(ctx.state, side) {
                if unit_view(ctx.state, unit).attack >= reap_attack {
                    doomed.push(unit.id.clone());
                }
            }
        }
        doomed
            .into_iter()
            .map(|id| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))))
            .collect()
    })
}

fn strike(pierce: bool) -> ActivationDecl {
    ActivationDecl {
        id: ABILITY.to_string(),
        label: "Deal damage".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let mut hit = json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") });
            if pierce {
                hit["ignoreArmor"] = json!(true);
            }
            vec![damage(json_as(hit))]
        }),
    }
}

/// R5865961: the controller's own plays, never this card's own, nor a cast on draw.
fn refresh_after_play(radiant: bool) -> TriggerDef {
    TriggerDef::new(
        if radiant {
            "81.3r-after-you-play-a-card"
        } else {
            "81.3-after-you-play-a-card"
        },
        &[GameEventType::CardResolved],
        move |ctx, event| {
            if cast_on_draw_event(event) {
                return vec![];
            }
            let GameEvent::CardResolved {
                player, instance_id, ..
            } = event
            else {
                return vec![];
            };
            let Some(me) = ctx.self_.as_ref() else {
                return vec![];
            };
            if *player != ctx.controller || *instance_id == me.id {
                return vec![];
            }
            vec![remember_onto(json_as(json!({
                "target": { "of": "self" },
                "key": ACTIVATIONS_MEMORY_KEY,
                "value": { "turn": -1 },
            })))]
        },
    )
}

fn reaper(radiant: bool) -> Script {
    Script {
        // R9131000: it prints Indestructible alone.
        static_flags: Some(StaticFlags {
            indestructible_is_immutable: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(reap(radiant)),
        activations: vec![strike(radiant)],
        triggers: vec![refresh_after_play(radiant)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_hero_armor(reaper(false)),
        radiant: with_hero_armor(reaper(true)),
    }
}

/// R767000, R8566003: through #8566 its Cry gave no Armor.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: reaper(false),
        radiant: reaper(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BIG: &str = "stand-in (1) 5/5";
    const SMALL: &str = "stand-in (1) 4/40";
    const ARMORED: &str = "stand-in (1) 0/40 Armor 9";

    fn board(radiant: bool, seed: &str, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER, MR_TOKEN], "field": mine, "mana": 10 },
            "p2": { "field": theirs, "hand": [FILLER] },
        }))
    }

    fn on_field(s: &Scenario, player: PlayerId) -> Vec<String> {
        active_units_of(s.state(), player)
            .iter()
            .map(|card| card.def_id.clone())
            .collect()
    }

    fn uses(s: &Scenario) -> i32 {
        let card = s.card(ID);
        jackioh_engine::subsystems::activate::ability_uses_this_turn(s.state(), card, ABILITY)
    }

    #[test]
    fn r9131000_either_face_is_indestructible_and_so_immutable() {
        for radiant in [false, true] {
            let mut s = board(radiant, "vg-081-3-keywords", json!([]), json!([]));
            s.play(ID, json!({}));
            let keywords = jackioh_engine::layers::keywords_of(s.state(), s.card(ID));
            assert!(has_keyword(&keywords, KeywordKind::Indestructible));
            assert!(!has_keyword(&keywords, KeywordKind::Immutable), "R9131000: not printed");
            assert!(jackioh_engine::layers::is_immutable(s.state(), s.card(ID)));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_destroys_every_unit_with_5_or_more_attack_on_both_sides() {
            let mut s = board(false, "vg-081-3-cry", json!([BIG, SMALL]), json!([BIG, SMALL]));
            s.play(ID, json!({}));
            assert_eq!(on_field(&s, P1).len(), 1);
            assert_eq!(on_field(&s, P2).len(), 1);
            assert!(on_field(&s, P1).iter().chain(on_field(&s, P2).iter()).all(|def| def != BIG));
        }

        #[test]
        fn its_activate_deals_2_and_armor_soaks_it() {
            let mut s = board(false, "vg-081-3-hit", json!([]), json!([ARMORED]));
            s.play(ID, json!({}));
            let armored = s.unit_at(P2, 1).id;
            s.activate(ID, json!({ "targets": pick::id(&armored) }));
            assert_eq!(s.card(&armored).damage, 0, "no Pierce on the base face");
            let before = s.state().players.p2.hero.health;
            s.play(MR_TOKEN, json!({}));
            s.activate(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(s.state().players.p2.hero.health, before - 2);
        }

        #[test]
        fn r5865961_playing_a_card_refreshes_the_activate() {
            let mut s = board(false, "vg-081-3-refresh", json!([]), json!([]));
            s.play(ID, json!({}));
            // Not its own play: the refresh writes the uses record, so none is there after it lands.
            assert_eq!(s.card(ID).memory.get(ACTIVATIONS_MEMORY_KEY), None);
            assert_eq!(uses(&s), 0);
            s.activate(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(uses(&s), 1);
            s.play(MR_TOKEN, json!({}));
            assert_eq!(uses(&s), 0, "refreshed");
            s.activate(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(uses(&s), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_destroys_only_enemy_units_with_5_or_more_attack() {
            let mut s = board(true, "vg-081-3-rcry", json!([BIG, SMALL]), json!([BIG, SMALL]));
            s.play(ID, json!({}));
            assert_eq!(on_field(&s, P1).len(), 2);
            assert_eq!(on_field(&s, P2).len(), 1);
        }

        #[test]
        fn its_activate_deals_3_with_pierce() {
            let mut s = board(true, "vg-081-3-rhit", json!([]), json!([ARMORED]));
            s.play(ID, json!({}));
            let armored = s.unit_at(P2, 1).id;
            s.activate(ID, json!({ "targets": pick::id(&armored) }));
            assert_eq!(s.card(&armored).damage, 3);
        }

        #[test]
        fn r5865961_the_radiant_face_refreshes_too() {
            let mut s = board(true, "vg-081-3-rrefresh", json!([]), json!([]));
            s.play(ID, json!({}));
            s.activate(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            s.play(MR_TOKEN, json!({}));
            assert_eq!(uses(&s), 0);
        }
    }

    #[test]
    fn r8566003_its_cry_gives_your_hero_3_armor_radiant_6() {
        use crate::scripts::vainglorious::c081_the_mimicked_otherworld::armor_from_cry;
        assert_eq!(armor_from_cry(super::ID, false, None), 3);
        assert_eq!(armor_from_cry(super::ID, true, None), 6);
        assert_eq!(armor_from_cry(super::ID, false, Some(super::script_before_balance_vg_ii())), 0);
    }
}
