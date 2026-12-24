//! SPEC §8.16 VG #81.1 Mimicked Frost Lich (R5865100, R1, R384, R346, R4577000, R5865960).
//! Also R767000 and R9131000 (Immutable by its script, not its text).
//! A Field Spell token of #81. Cry: summon a Mimicked Elemental (#81.2), Radiant on the Radiant face. Activate,
//! once a turn: 1 damage (Radiant 2) with Pierce to any character; if a Unit target left the field since, an
//! Elemental is summoned.
//! Since #8566 its Cry also gives your hero `armor` Armor (3, Radiant 6; `with_hero_armor`, R8566003).

use jackioh_engine::prelude::*;

use super::c081_the_mimicked_otherworld::with_hero_armor;
use jackioh_engine::stays::{exit_mark, left_field_after};

pub const ID: &str = "vainglorious-081-1";

pub(crate) const ELEMENTAL: &str = "vainglorious-081-2";

const ABILITY: &str = "frostbite";

fn summon_elemental(radiant: bool) -> Effect {
    summon(json_as(json!({ "defId": ELEMENTAL, "radiant": radiant })))
}

fn bolt(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: ABILITY.to_string(),
        label: "Deal damage with Pierce".to_string(),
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
            let unit = instance_of(ctx, &TargetSpec::Chosen { index: None });
            let mark = exit_mark(ctx.state);
            let hit = damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
                "ignoreArmor": true,
            })));
            let Some(unit) = unit else {
                return vec![hit];
            };
            vec![
                hit,
                after_state_check(move |after| {
                    if !left_field_after(after.state, mark, &unit.id) {
                        return vec![];
                    }
                    vec![summon_elemental(radiant)]
                }),
            ]
        }),
    }
}

fn lich(radiant: bool) -> Script {
    Script {
        // R9131000: it prints Indestructible alone.
        static_flags: Some(StaticFlags {
            indestructible_is_immutable: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| vec![summon_elemental(radiant)])),
        activations: vec![bolt(radiant)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_hero_armor(lich(false)),
        radiant: with_hero_armor(lich(true)),
    }
}

/// R767000, R8566003: through #8566 its Cry gave no Armor.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: lich(false),
        radiant: lich(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const FRAIL: &str = "stand-in (1) 1/1";
    const TOUGH: &str = "stand-in (1) 0/40";
    const ARMORED: &str = "stand-in (1) 0/40 Armor 9";

    fn board(radiant: bool, seed: &str, enemy: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
            "p2": { "field": [enemy], "hand": [FILLER] },
        }))
    }

    fn elementals(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|card| card.def_id == ELEMENTAL)
            .cloned()
            .collect()
    }

    fn bolt_at(s: &mut Scenario, id: &str) {
        s.activate(ID, json!({ "targets": pick::id(id) }));
    }

    #[test]
    fn r9131000_either_face_is_indestructible_and_so_immutable() {
        for radiant in [false, true] {
            let mut s = board(radiant, "vg-081-1-keywords", TOUGH);
            s.play(ID, json!({}));
            let keywords = jackioh_engine::layers::keywords_of(s.state(), s.card(ID));
            assert!(has_keyword(&keywords, KeywordKind::Indestructible));
            assert!(!has_keyword(&keywords, KeywordKind::Immutable), "R9131000: not printed");
            assert!(jackioh_engine::layers::is_immutable(s.state(), s.card(ID)));
        }
    }

    fn cry_summons_one(radiant: bool) {
        let mut s = board(radiant, "vg-081-1-cry", TOUGH);
        s.play(ID, json!({}));
        let summoned = elementals(&s);
        assert_eq!(summoned.len(), 1);
        assert_eq!(summoned[0].radiant, radiant);
    }

    fn a_kill_summons_another(radiant: bool) {
        let mut s = board(radiant, "vg-081-1-kill", FRAIL);
        s.play(ID, json!({}));
        let frail = s.unit_at(P2, 1).id;
        bolt_at(&mut s, &frail);
        s.expect_in_zone(frail.as_str(), "graveyard");
        let summoned = elementals(&s);
        assert_eq!(summoned.len(), 2);
        assert!(summoned.iter().all(|card| card.radiant == radiant));
    }

    fn pierces_armor_and_a_survivor_summons_nothing(radiant: bool, amount: i32) {
        let mut s = board(radiant, "vg-081-1-pierce", ARMORED);
        s.play(ID, json!({}));
        let armored = s.unit_at(P2, 1).id;
        bolt_at(&mut s, &armored);
        assert_eq!(s.card(&armored).damage, amount, "Armor is skipped");
        assert_eq!(elementals(&s).len(), 1);
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_summons_a_mimicked_elemental() {
            cry_summons_one(false);
        }

        #[test]
        fn r5865960_its_activate_kills_a_unit_and_summons_another_elemental() {
            a_kill_summons_another(false);
        }

        #[test]
        fn r5865960_its_activate_deals_1_with_pierce_and_a_survivor_summons_nothing() {
            pierces_armor_and_a_survivor_summons_nothing(false, 1);
        }

        #[test]
        fn r5865960_a_hit_on_a_hero_summons_nothing() {
            let mut s = board(false, "vg-081-1-hero", TOUGH);
            s.play(ID, json!({}));
            let before = s.state().players.p2.hero.health;
            s.activate(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            assert_eq!(s.state().players.p2.hero.health, before - 1);
            assert_eq!(elementals(&s).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_summons_a_radiant_mimicked_elemental() {
            cry_summons_one(true);
        }

        #[test]
        fn r5865960_its_activate_kill_summons_a_radiant_elemental() {
            a_kill_summons_another(true);
        }

        #[test]
        fn its_activate_deals_2_with_pierce() {
            pierces_armor_and_a_survivor_summons_nothing(true, 2);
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
